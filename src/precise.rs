//! From audio to timed sentences with the larger recognizer, which also hears singing. It makes things up where nobody
//! speaks, so what it says is checked against where a voice is heard.
use crate::listen::{second, Event, Job, Sentence, Sound};
use crate::media::{self, RATE};
use crate::os;
use crate::subtitles::{width, LINE};
use crate::voice::{self, Ear, CHUNK, FAINT};
use crate::whisper::{is_stop, Whisper, Word, AROUND, HOP, WINDOW};
use anyhow::Result;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Hypotheses followed at a time. More of them take longer and hardly change the result.
pub const BEAM: usize = 1;
/// A viewer catches up with a model that needs more than this much of the time the sound lasts. The first windows may
/// have met a busy computer, so they are judged less strictly.
const BEHIND: f64 = 0.8;
const TRIAL: usize = 3;
const HOPELESS: f64 = 1.5;
/// Nobody says this many words a second, in sentences of at least `WORDS`.
const FASTEST: f64 = 8.0;
const WORDS: usize = 6;
/// A computer needs this to keep up: threads and memory (GiB, a little less than what the label says).
const THREADS: usize = 8;
const MEMORY: f64 = 7.0;

/// Whether this computer is likely to keep up with the larger model.
pub fn suits() -> bool {
    #[cfg(target_arch = "x86_64")]
    let fast = std::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    let fast = true;
    let many = std::thread::available_parallelism().is_ok_and(|n| n.get() >= THREADS);
    fast && many && os::memory().is_some_and(|m| m as f64 >= MEMORY * (1u64 << 30) as f64)
}

/// One per core, leaving the player and the translator some room.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6)
}

pub enum Heard {
    All {
        spoke: bool,
    },
    /// Too slow: from the second `at` on, this is the sound still to be written down.
    Until {
        at: f64,
        rest: Sound,
    },
}

pub fn listen(
    mut whisper: Whisper,
    vad: &Path,
    job: &Job,
    early: Vec<Sound>,
    audio: &mut media::Audio,
    emit: &mut dyn FnMut(Event),
) -> Result<Heard> {
    let vad = voice::model(vad)?;
    let mut ears = (Ear::default(), Ear::default());
    let mut early = early.into_iter();
    // The sound from sample `start` on. The model hears it as recorded: it learned with music and noise.
    let (mut plain, mut voice, mut start) = (vec![0.0; AROUND], Vec::new(), 0);
    let mut gate = Gate::default();
    let (mut at, mut ended, mut windows, mut spent) = (0, false, 0, Duration::ZERO);
    let running = || !job.cancel.load(Ordering::Relaxed);
    loop {
        while !ended && plain.len() < WINDOW * HOP + 2 * AROUND {
            if !running() {
                return Ok(Heard::All { spoke: true });
            }
            let s = match early.next() {
                Some(s) => s,
                None => second(audio)?,
            };
            ended = s.plain.is_empty();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            ears.0.hear(&vad, &s.plain, |_, p| a.push(p));
            ears.1.hear(&vad, &s.voice, |_, p| b.push(p));
            gate.voice.extend(a.iter().zip(&b).map(|(a, b)| a.max(*b) > FAINT));
            plain.extend(s.plain);
            voice.extend(s.voice);
        }
        if !running() {
            return Ok(Heard::All { spoke: true });
        }
        let frames = (voice.len() / HOP).min(WINDOW);
        // What is left after the last whole window is too short to say anything.
        if frames < 20 {
            return Ok(Heard::All { spoke: gate.close(emit) });
        }
        let began = Instant::now();
        let mut window = plain[..plain.len().min(frames * HOP + 2 * AROUND)].to_vec();
        window.resize(frames * HOP + 2 * AROUND, 0.0);
        let (lines, next) = whisper.hear(&window, at, frames, &running)?;
        if !running() {
            return Ok(Heard::All { spoke: true });
        }
        gate.pass(lines.iter().flat_map(|l| sentences(l)).collect(), emit);
        let step = (next - at) * HOP;
        plain.drain(..step.min(plain.len()));
        voice.drain(..step.min(voice.len()));
        start += step;
        at = next;
        let heard = start as f64 / RATE as f64;
        emit(Event::Until(gate.waiting.first().map_or(heard, |s| s.start.min(heard))));

        spent += began.elapsed();
        windows += 1;
        let seconds = at as f64 / 100.0;
        let limit = if windows < TRIAL { HOPELESS } else { BEHIND };
        if !job.patient && !ended && spent.as_secs_f64() > limit * seconds {
            gate.close(emit);
            plain.drain(..AROUND);
            return Ok(Heard::Until { at: seconds, rest: Sound { plain, voice } });
        }
    }
}

/// Breaks what was heard at stops and pauses, and where it would not fit in one subtitle.
fn sentences(line: &[Word]) -> Vec<Sentence> {
    let mut words = line.to_vec();
    for i in 0..words.len() {
        // The end of a word is exact; its beginning spreads over the silence before it.
        let first = i == 0 || is_stop(&line[i - 1].text);
        if first || words[i].end - words[i].start > 2.0 {
            words[i].start = words[i].start.max(words[i].end - 0.25);
        }
    }
    let mut groups: Vec<&[Word]> = Vec::new();
    let mut from = 0;
    for i in 1..=words.len() {
        // A single word held for long is often followed by the rest of its phrase.
        let pause = if i - from > 1 { 1.0 } else { 2.5 };
        if i == words.len() || is_stop(&words[i - 1].text) || words[i].start - words[i - 1].end > pause {
            split(&words[from..i], &mut groups);
            from = i;
        }
    }
    let said = |g: &&[Word]| {
        let n = tokens(&text(g)).len();
        n > 0 && (n < WORDS || n as f64 / (g[g.len() - 1].end - g[0].start).max(0.1) <= FASTEST)
    };
    groups.into_iter().filter(said).map(|g| Sentence { start: g[0].start, end: g[g.len() - 1].end, text: text(g) }).collect()
}

fn text(words: &[Word]) -> String {
    words.iter().map(|w| w.text.as_str()).collect::<String>().trim().into()
}

fn split<'a>(words: &'a [Word], out: &mut Vec<&'a [Word]>) {
    if width(&text(words)) <= 2 * LINE || words.len() <= 3 {
        out.push(words);
        return;
    }
    let middle = words.len() as f64 / 2.0;
    let good = |i: usize| {
        let phrase = words[i].text.trim_start().starts_with(char::is_uppercase) || words[i - 1].text.ends_with([',', '，', '、', '،']);
        words[i].start - words[i - 1].end + if phrase { 0.5 } else { 0.0 } - (i as f64 - middle).abs() * 0.02
    };
    let at = (2..words.len() - 1).max_by(|&a, &b| good(a).total_cmp(&good(b))).unwrap_or(words.len() / 2);
    split(&words[..at], out);
    split(&words[at..], out);
}

/// Words without case or punctuation.
fn tokens(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace(['’', '‘'], "'");
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '\'');
    words.map(|w| w.trim_matches('\'').to_string()).filter(|w| !w.is_empty()).collect()
}

/// What the model tends to say over music and silence.
const STOCK: &[&str] = &[
    "thank you",
    "i'll see you next time",
    "i'll see you next time",
    "thanks for watching",
    "we'll be right back",
    "let's go",
    "bye",
    "you",
    "music",
    "gracias",
    "gracias por ver",
    "vielen dank",
    "danke",
    "merci",
    "obrigado",
];
/// Credits it learned from the subtitles it was trained on.
const CREDITS: &[&str] = &[
    "legendado por ",
    "legenda por ",
    "legendas por ",
    "legendas pela ",
    "legendas pelo ",
    "transcrição e legendas",
    "transcrição por ",
    "obrigado por assistir",
    "obrigada por assistir",
    "inscreva-se",
    "subtítulos por ",
    "subtítulos realizados",
    "subtitulos por ",
    "subtitulado por ",
    "gracias por ver",
    "sous-titrage",
    "sous-titres ",
    "merci d'avoir regard",
    "untertitel von",
    "untertitel der",
    "untertitelung",
    "untertitel im auftrag",
    "vielen dank fürs",
    "thanks for watching",
    "subtitles by ",
    "transcription by castingwords",
    "sottotitoli creati",
    "sottotitoli e revisione",
    "sottotitoli a cura",
];

/// Lets through what somebody said.
#[derive(Default)]
struct Gate {
    /// Whether there is a voice in each chunk of sound so far.
    voice: Vec<bool>,
    /// Somebody does speak, or sing, in this recording.
    open: bool,
    different: HashSet<String>,
    waiting: Vec<Sentence>,
    spoke: bool,
}

/// In a recording with a voice in less than this part of it, different words are needed to believe that it is one.
const VOICED: f64 = 0.10;
const VOCABULARY: usize = 15;

impl Gate {
    /// The part with a voice of what was heard between two moments.
    fn voiced(&self, from: f64, to: f64) -> f64 {
        let chunk = |t: f64| ((t.max(0.0) * RATE as f64) as usize / CHUNK).min(self.voice.len());
        let v = &self.voice[chunk(from)..chunk(to)];
        v.iter().filter(|v| **v).count() as f64 / v.len().max(1) as f64
    }

    fn believes(&self, s: &Sentence) -> bool {
        let words = tokens(&s.text);
        let all = words.join(" ");
        if CREDITS.iter().any(|c| all.starts_with(&tokens(c).join(" "))) || s.text.to_lowercase().contains("amara.org") {
            return false;
        }
        // “Legenda Fulana de Tal”
        let mut first = s.text.split_whitespace();
        let label = first.next().is_some_and(|w| ["legenda", "legendas"].contains(&w.to_lowercase().as_str()));
        if label && first.next().is_some_and(|w| w.starts_with(char::is_uppercase)) {
            return false;
        }
        let circles = words.len() >= WORDS && words.iter().collect::<HashSet<_>>().len() <= 2;
        // Around it, and never less than half a minute.
        let quiet = || self.voiced(s.start - 15.0, s.start + 15.0) < VOICED / 2.0;
        !((circles || STOCK.contains(&all.as_str())) && quiet())
    }

    fn pass(&mut self, said: Vec<Sentence>, emit: &mut dyn FnMut(Event)) {
        for s in said {
            if !self.believes(&s) {
                continue;
            }
            let words = tokens(&s.text);
            if !STOCK.contains(&words.join(" ").as_str()) {
                self.different.extend(words);
            }
            self.waiting.push(s);
        }
        self.open = self.open || self.different.len() >= VOCABULARY;
        if self.open {
            self.let_through(emit);
        }
    }

    fn let_through(&mut self, emit: &mut dyn FnMut(Event)) {
        self.spoke |= !self.waiting.is_empty();
        self.waiting.drain(..).for_each(|s| emit(Event::Sentence(s)));
    }

    /// At the end. Whether anyone spoke.
    fn close(&mut self, emit: &mut dyn FnMut(Event)) -> bool {
        if self.open || self.voiced(0.0, f64::MAX) >= VOICED {
            self.let_through(emit);
        }
        self.spoke
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words one after the other, each with its length and the pause before it.
    fn line(words: &[(&str, f64, f64)]) -> Vec<Word> {
        let mut at = 0.0;
        let word = |&(text, pause, length): &(&str, f64, f64)| {
            let start = at + pause;
            at = start + length;
            Word { start, end: at, text: text.into() }
        };
        words.iter().map(word).collect()
    }

    fn said(start: f64, text: &str) -> Sentence {
        Sentence { start, end: start + 2.0, text: text.into() }
    }

    /// What gets through of `all`, in a recording of five minutes with a voice in the first `voiced` seconds.
    fn through(voiced: f64, all: &[Sentence]) -> Vec<String> {
        let chunks = |t: f64| (t * RATE as f64) as usize / CHUNK;
        let mut out = Vec::new();
        let mut emit = |e| match e {
            Event::Sentence(s) => out.push(s.text),
            _ => unreachable!(),
        };
        let mut gate = Gate { voice: (0..chunks(300.0)).map(|i| i < chunks(voiced)).collect(), ..Default::default() };
        gate.pass(all.to_vec(), &mut emit);
        let spoke = gate.close(&mut emit);
        assert_eq!(spoke, !out.is_empty());
        out
    }

    #[test]
    fn breaks_at_stops_and_pauses() {
        let s = sentences(&line(&[(" Oh,", 0.0, 4.0), (" no.", 0.2, 0.3), (" It", 2.0, 0.2), (" rains", 0.0, 0.5), (" again", 1.5, 0.5)]));
        assert_eq!(s.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Oh, no.", "It rains", "again"]);
        assert_eq!((s[0].start, s[0].end), (3.75, 4.5), "the first word does not start with the silence");
    }

    #[test]
    fn long_phrases_fit_in_a_subtitle() {
        let words: Vec<_> = (0..40).map(|i| (" palavra", if i == 11 { 0.8 } else { 0.0 }, 0.3)).collect();
        let s = sentences(&line(&words));
        assert!(s.len() > 3 && s.iter().all(|s| width(&s.text) <= 2 * LINE), "{s:?}");
        assert_eq!(s.iter().map(|s| tokens(&s.text).len()).sum::<usize>(), 40);
    }

    #[test]
    fn nobody_speaks_that_fast() {
        let words = |length| (0..8).map(|i| ([" a", " b", " c", " d"][i % 4], 0.0, length)).collect::<Vec<_>>();
        assert!(sentences(&line(&words(0.05))).is_empty());
        assert_eq!(sentences(&line(&words(0.2))).len(), 1);
    }

    #[test]
    fn instrumental_music_says_nothing() {
        assert!(through(0.0, &[said(10.0, "Thank you."), said(200.0, "I love you so much")]).is_empty());
        // Few words, but a voice: someone does speak.
        assert_eq!(through(60.0, &[said(10.0, "Hello?")]), ["Hello?"]);
        // Hardly a voice, but a whole verse: someone sings.
        let verse = "one of these days the ground will drop out from beneath your feet and your heart will stop";
        assert_eq!(through(5.0, &[said(100.0, verse), said(200.0, "Thank you.")]), [verse]);
    }

    #[test]
    fn drops_credits_and_loops() {
        let credits =
            ["Legenda Adriana Zanotto", "Legendas pela comunidade Amara.org", "Untertitel im Auftrag des ZDF", "Sous-titrage ST' 501"];
        for c in credits {
            assert!(through(300.0, &[said(10.0, c)]).is_empty(), "{c}");
        }
        assert_eq!(through(300.0, &[said(10.0, "Legendas ajudam muita gente.")]).len(), 1);
        assert!(through(40.0, &[said(200.0, "la la la la la la la")]).is_empty());
        assert_eq!(through(40.0, &[said(20.0, "la la la la la la la")]).len(), 1);
    }
}
