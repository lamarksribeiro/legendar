//! From audio to timed sentences: finds out which language is spoken, then transcribes with that language's model.
use crate::language;
use crate::media::{self, Input, RATE};
use crate::models::{manifest, Store};
use crate::precise::{self, Heard};
use crate::song::Judge;
use crate::voice::Clearest;
use crate::whisper::{is_stop, Whisper};
use anyhow::{anyhow, Context, Result};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tinyasr::{Models, Transcription, Word, DEFAULT_BEAM};

/// The recognizer may hold up to this much audio (seconds) before it gives out a sentence.
const HOLD: f64 = 20.0;
/// Where speech starts and ends, for the recognizer. Low enough for singing and for voices under music: what is not
/// speech after all, it mostly leaves unwritten.
const VOICE: (f32, f32) = (0.1, 0.05);

#[derive(Clone, Debug, PartialEq)]
pub struct Sentence {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug)]
pub enum Event {
    Download {
        done: u64,
        total: u64,
    },
    Listening,
    Language(String),
    Sentence(Sentence),
    /// Everything said before this moment has been given out.
    Until(f64),
    /// The larger model is the one that writes, or it is not, when the job left it open or could not have it its way. If
    /// it is, it begins again what the small one wrote while that was not known.
    Precise(bool),
    /// This computer cannot keep up with the larger model.
    Slow,
    Finished,
    /// The audio ended without anyone speaking.
    NoSpeech,
    Failed(String),
}

pub struct Job {
    pub input: Input,
    /// Spoken language, when the person chose it.
    pub language: Option<String>,
    /// With the larger model, where it is the better one; `None`: if it is a song.
    pub precise: Option<bool>,
    /// Nobody is watching: it may take its time.
    pub patient: bool,
    /// The part to hear (seconds).
    pub from: f64,
    pub to: f64,
    pub cancel: Arc<AtomicBool>,
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4)
}

pub fn run(store: &Store, job: Job, emit: &mut dyn FnMut(Event)) {
    let cancelled = || job.cancel.load(Ordering::Relaxed);
    // Inside, time counts from where this job begins.
    let heard = listen(store, &job, &mut |e| {
        emit(match e {
            Event::Sentence(s) => Event::Sentence(Sentence { start: s.start + job.from, end: s.end + job.from, ..s }),
            Event::Until(t) => Event::Until(t + job.from),
            e => e,
        })
    });
    match heard {
        _ if cancelled() => {}
        Ok(true) => emit(Event::Finished),
        Ok(false) => emit(Event::NoSpeech),
        Err(e) => emit(Event::Failed(format!("{e:#}"))),
    }
}

/// The same sound twice.
#[derive(Clone)]
pub struct Sound {
    /// As recorded: what tells languages apart best.
    pub plain: Vec<f32>,
    /// With the voice brought forward: what is usually easiest to write down.
    pub voice: Vec<f32>,
}

/// One second of audio at a time; empty at the end.
pub fn second(audio: &mut media::Audio) -> Result<Sound> {
    let mut buf = vec![0u8; RATE * 4];
    let mut n = 0;
    while n < buf.len() {
        match audio.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    let value = |a, b| i16::from_le_bytes([a, b]) as f32 / 32768.0;
    Ok(buf[..n].as_chunks::<4>().0.iter().map(|[a, b, c, d]| (value(*a, *b), value(*c, *d))).unzip())
        .map(|(plain, voice)| Sound { plain, voice })
}

fn listen(store: &Store, job: &Job, emit: &mut dyn FnMut(Event)) -> Result<bool> {
    let running = || !job.cancel.load(Ordering::Relaxed);
    let mut audio = media::open(&job.input, job.from, job.to)?;
    let mut heard: Vec<Sound> = Vec::new();
    // It works on the side while the language is found out.
    let mut judge = job.precise.is_none().then(|| Judge::new(&job.input));
    let vad = store.vad(&mut |_, _| running())?;

    let told = || job.input.found.as_ref()?.language.clone().filter(|l| manifest().speech_for(l).is_some());
    let language = match job.language.clone().or_else(told) {
        Some(l) => l,
        None => {
            let mut next = || {
                let s = second(&mut audio)?;
                heard.push(s.clone());
                Ok(s)
            };
            match language::identify(store, &vad, &mut next, &running, emit)? {
                Some(l) => l,
                None => return Ok(false),
            }
        }
    };
    emit(Event::Language(language.clone()));

    // Live, there is no time to hear half a minute before writing.
    let mut precise = if job.input.live || !manifest().is_precise(&language) { Some(false) } else { job.precise };
    if let Some(judge) = judge.as_mut().filter(|_| precise.is_none()) {
        heard.iter().for_each(|s| judge.hear(&s.plain));
        precise = judge.verdict(false);
    }
    if let Some(p) = precise.filter(|_| precise != job.precise) {
        emit(Event::Precise(p));
    }
    if precise.is_none() {
        // A film does not wait to be told from a song: the small one begins, and mostly stays.
        match fast(store, &vad, job, &language, 0.0, heard, judge, &mut audio, emit)? {
            Small::All { spoke } => return Ok(spoke),
            Small::Song(all) => heard = all,
        }
        emit(Event::Precise(true));
    }
    if precise != Some(false) {
        // Without it (no network, no room on the disk) the small one does.
        let dir = store.speech_large(&mut |done, total| {
            emit(Event::Download { done, total });
            running()
        });
        if !running() {
            return Ok(true);
        }
        emit(Event::Listening);
        // One at a time: a job that was cancelled may still be finishing a window, and two would take twice the memory.
        static ALONE: Mutex<()> = Mutex::new(());
        let alone = ALONE.lock();
        if !running() {
            return Ok(true);
        }
        if let Ok(whisper) = dir.and_then(|d| Whisper::open(&d, &language, precise::threads(), precise::BEAM)) {
            let heard = precise::listen(whisper, &vad, job, heard, &mut audio, emit)?;
            drop(alone);
            return match heard {
                Heard::All { spoke } => Ok(spoke),
                Heard::Until { at, rest } => {
                    emit(Event::Slow);
                    // An empty one would mean the end.
                    let rest = Some(rest).filter(|r| !r.plain.is_empty()).into_iter().collect();
                    fast(store, &vad, job, &language, at, rest, None, &mut audio, emit).map(|_| true)
                }
            };
        }
        emit(Event::Precise(false));
    }
    match fast(store, &vad, job, &language, 0.0, heard, None, &mut audio, emit)? {
        Small::All { spoke } => Ok(spoke),
        Small::Song(_) => unreachable!("nobody was asked"),
    }
}

enum Small {
    All {
        spoke: bool,
    },
    /// It is a song, and this is all the sound so far.
    Song(Vec<Sound>),
}

/// With the small models, from the second `at` of the recording, where `early` begins, for as long as `judge` does not
/// say that it is a song.
#[allow(clippy::too_many_arguments)]
fn fast(
    store: &Store,
    vad: &Path,
    job: &Job,
    language: &str,
    at: f64,
    early: Vec<Sound>,
    mut judge: Option<Judge>,
    audio: &mut media::Audio,
    emit: &mut dyn FnMut(Event),
) -> Result<Small> {
    let running = || !job.cancel.load(Ordering::Relaxed);
    let bundle = manifest().speech_for(language).ok_or_else(|| anyhow!("no speech model for “{language}”"))?;
    let file = store.speech(bundle, &mut |done, total| {
        emit(Event::Download { done, total });
        running()
    })?;
    emit(Event::Listening);
    let mut best = Clearest::new(vad)?;
    let mut models = Models::load_file(file, vad).map_err(anyhow::Error::msg)?;
    models.set_threads(threads());
    models.soften_vad(VOICE.0, VOICE.1);
    // Bundles name script variants ("zh-Hans", "zh-Hant"); the first is the most used one.
    let code = models.langs().into_iter().find(|c| crate::langs::base(c) == language).context("language missing in model")?.to_string();
    let mut asr = Transcription::new(&models, &code, DEFAULT_BEAM).map_err(anyhow::Error::msg)?;

    let mut words: Vec<Word> = Vec::new();
    let mut spoke = false;
    let mut seconds = 0.0;
    early.iter().for_each(|s| best.hear(s));
    let mut early = early.into_iter();
    // What the larger one would have to hear again.
    let mut kept = Vec::new();
    loop {
        if !running() {
            return Ok(Small::All { spoke: true });
        }
        let sound = match early.next() {
            Some(s) => s,
            None => {
                let s = second(audio)?;
                best.hear(&s);
                judge.iter_mut().for_each(|j| j.hear(&s.plain));
                s
            }
        };
        if let Some(j) = &mut judge {
            let end = sound.plain.is_empty();
            if !end {
                kept.push(sound.clone());
            }
            match j.verdict(end) {
                Some(true) => {
                    kept.extend(early);
                    return Ok(Small::Song(kept));
                }
                Some(false) => {
                    (judge, kept) = (None, Vec::new());
                    emit(Event::Precise(false));
                }
                None => {}
            }
        }
        let pcm = best.of(&sound);
        let end = pcm.is_empty();
        if end {
            asr.finish();
        } else {
            asr.push(pcm);
            seconds += pcm.len() as f64 / RATE as f64;
        }
        for piece in asr.by_ref() {
            for w in piece {
                if words.last().is_some_and(|l| w.start - l.end > 1.0) {
                    spoke |= flush(&mut words, at, emit);
                }
                let stop = is_stop(&w.text) || w.text.trim_end().ends_with('…');
                words.push(w);
                if stop {
                    spoke |= flush(&mut words, at, emit);
                }
            }
        }
        if end {
            spoke |= flush(&mut words, at, emit);
            return Ok(Small::All { spoke });
        }
        emit(Event::Until(at + (seconds - HOLD).max(0.0)));
    }
}

fn flush(words: &mut Vec<Word>, at: f64, emit: &mut dyn FnMut(Event)) -> bool {
    let said = words.iter().any(|w| w.text.chars().any(char::is_alphanumeric));
    if said {
        let mut text = String::new();
        for w in words.iter() {
            if !w.join && !text.is_empty() {
                text.push(' ');
            }
            text.push_str(w.text.trim());
        }
        emit(Event::Sentence(Sentence { start: at + words[0].start as f64, end: at + words[words.len() - 1].end as f64, text }));
    }
    words.clear();
    said
}
