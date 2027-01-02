//! Whisper large-v3-turbo on CTranslate2: one window of sound in, words with times out.
//!
//! The rules around the model (when to try again, how tokens become segments and words get their times) are those of
//! OpenAI's reference code and of faster-whisper.
use crate::media::RATE;
use anyhow::{ensure, Context, Result};
use ct2rs::{ComputeType, Config};
use ct2rs_sys::{StorageView, WhisperOptions};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::io::Write;
use std::path::Path;

/// Samples per frame, and frames the model hears at a time (30 s).
pub const HOP: usize = RATE / 100;
pub const WINDOW: usize = 3000;
const FFT: usize = 400;
const BINS: usize = FFT / 2 + 1;
/// Samples the spectrogram looks at on each side of the window.
pub const AROUND: usize = FFT / 2;

/// Each attempt at a window is a little more random than the one before.
const TEMPERATURES: [f32; 3] = [0.0, 0.4, 0.8];
/// Text that compresses more than this goes in circles; a likelihood below this is a guess.
const CIRCLES: f32 = 2.4;
const GUESS: f32 = -1.0;
const SILENCE: f32 = 0.6;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    /// With the space before it, in the scripts that have one.
    pub text: String,
}

pub struct Whisper {
    model: ct2rs_sys::Whisper,
    mel: Mel,
    /// The bytes that each token stands for.
    vocabulary: Vec<Vec<u8>>,
    prompt: Vec<String>,
    prompt_ids: Vec<usize>,
    end: usize,
    /// The first of the tokens that tell time, in steps of 20 ms.
    time: usize,
    spaces: bool,
    beam: usize,
    /// The loudest sound so far: it sets the floor of the spectrogram.
    loudest: f32,
    /// When the last word ended.
    last: f64,
}

/// A piece of a window, as the model cut it: seconds from the start of the window, and tokens.
struct Segment {
    start: f64,
    end: f64,
    tokens: Vec<usize>,
}

impl Whisper {
    pub fn open(dir: &Path, language: &str, threads: usize, beam: usize) -> Result<Self> {
        let names: Vec<String> = serde_json::from_slice(&std::fs::read(dir.join("vocabulary.json"))?)?;
        let prompt = ["<|startoftranscript|>".to_string(), format!("<|{language}|>"), "<|transcribe|>".into()];
        let id = |t: &str| names.iter().position(|n| n == t).with_context(|| format!("no {t} in the model"));
        let prompt_ids = prompt.iter().map(|t| id(t)).collect::<Result<_>>()?;
        let (end, time) = (id("<|endoftext|>")?, id("<|0.00|>")?);
        let cfg = Config { compute_type: ComputeType::INT8, num_threads_per_replica: threads, ..Default::default() };
        let model = ct2rs_sys::Whisper::new(dir, cfg)?;
        let bytes = bytes_of_characters();
        Ok(Self {
            mel: Mel::new(model.n_mels()),
            model,
            vocabulary: names.iter().map(|n| n.chars().filter_map(|c| bytes.get(&c).copied()).collect()).collect(),
            prompt: prompt.into(),
            prompt_ids,
            end,
            time,
            spaces: !["zh", "ja", "th", "lo", "my", "yue"].contains(&language),
            beam,
            loudest: f32::MIN,
            last: 0.0,
        })
    }

    /// Hears the `frames` that begin `at` frames into the recording, and says at which frame to go on. `sound` has
    /// `AROUND` more samples on each side.
    pub fn hear(&mut self, sound: &[f32], at: usize, frames: usize, running: &dyn Fn() -> bool) -> Result<(Vec<Vec<Word>>, usize)> {
        ensure!(frames <= WINDOW && sound.len() == frames * HOP + 2 * AROUND, "wrong window");
        let mut mel = self.mel.log(sound, frames, &mut self.loudest);
        let shape = [1, self.mel.bands, WINDOW];
        let heard = self.model.encode(&StorageView::new(&shape, &mut mel, Default::default())?, false)?;
        if !running() {
            return Ok((vec![], at + frames));
        }
        let Some(tokens) = self.write(&heard)? else { return Ok((vec![], at + frames)) };
        let (segments, next) = self.cut(&tokens, frames);
        let lines = self.time_words(&heard, segments, at, frames)?;
        // The model said that the last words go on past the window: hear them again, whole, in the next one.
        let next = match (next, lines.iter().flatten().last()) {
            (None, _) => at + frames,
            (Some(_), Some(w)) => (w.end * 100.0).round() as usize,
            (Some(n), None) => at + n,
        };
        Ok((lines, next.clamp(at + 100.min(frames), at + frames)))
    }

    /// The tokens for what is said; nothing when nobody speaks.
    fn write(&self, heard: &StorageView) -> Result<Option<Vec<usize>>> {
        let mut best: Option<(bool, f32, Vec<usize>)> = None;
        for t in TEMPERATURES {
            let o = WhisperOptions {
                beam_size: if t == 0.0 { self.beam } else { 1 },
                sampling_topk: if t == 0.0 { 1 } else { 0 },
                sampling_temperature: if t == 0.0 { 1.0 } else { t },
                return_scores: true,
                return_no_speech_prob: true,
                ..Default::default()
            };
            let r = self.model.generate(heard, std::slice::from_ref(&self.prompt), &o)?;
            let r = r.into_iter().next().context("no answer")?;
            let tokens = r.sequences_ids.into_iter().next().context("no answer")?;
            let n = tokens.len() as f32;
            let sure = r.scores.first().copied().unwrap_or(f32::MIN) * n / (n + 1.0);
            let circles = repetition(&self.text(&tokens)) > CIRCLES;
            let silence = r.no_speech_prob > SILENCE && sure < GUESS;
            if silence {
                return Ok(None);
            }
            let good = !circles && sure >= GUESS;
            if best.as_ref().is_none_or(|b| (!circles, sure) > (b.0, b.1)) {
                best = Some((!circles, sure, tokens));
            }
            if good {
                break;
            }
        }
        Ok(best.map(|b| b.2))
    }

    fn bytes(&self, tokens: &[usize]) -> Vec<u8> {
        tokens.iter().filter(|&&t| t < self.end).flat_map(|&t| &self.vocabulary[t]).copied().collect()
    }

    fn text(&self, tokens: &[usize]) -> String {
        String::from_utf8_lossy(&self.bytes(tokens)).trim().to_string()
    }

    /// Splits where the model put two times in a row. Also the frame to go on from, unless all of the window is done.
    fn cut(&self, tokens: &[usize], frames: usize) -> (Vec<Segment>, Option<usize>) {
        let seconds = |t: usize| (t - self.time) as f64 * 0.02;
        let is_time = |i: usize| tokens.get(i).is_some_and(|&t| t >= self.time);
        let n = tokens.len();
        let whole = n >= 2 && !is_time(n - 2) && is_time(n - 1);
        let mut cuts: Vec<usize> = (1..n).filter(|&i| is_time(i) && is_time(i - 1)).collect();
        if cuts.is_empty() {
            let last = tokens.iter().rev().find(|&&t| t > self.time);
            let end = last.map_or(frames as f64 / 100.0, |&t| seconds(t));
            return (vec![Segment { start: 0.0, end, tokens: tokens.to_vec() }], (!whole).then_some(frames));
        }
        if whole {
            cuts.push(n);
        }
        let mut from = 0;
        let mut segments = Vec::new();
        for c in cuts {
            let t = &tokens[from..c];
            if is_time(from) {
                segments.push(Segment { start: seconds(t[0]), end: seconds(t[t.len() - 1].max(t[0])), tokens: t.to_vec() });
            }
            from = c;
        }
        let next = (!whole).then(|| (tokens[from - 1].saturating_sub(self.time)) * 2);
        (segments, next)
    }

    /// The tokens of each word.
    fn words(&self, tokens: &[usize]) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        let mut from = 0;
        for i in 0..tokens.len() {
            let b = self.bytes(&tokens[from..=i]);
            // A character may take more than one token.
            let piece = match std::str::from_utf8(&b) {
                Ok(s) => s.to_string(),
                Err(_) if i + 1 == tokens.len() => String::from_utf8_lossy(&b).into_owned(),
                Err(_) => continue,
            };
            let n = i + 1 - from;
            from = i + 1;
            let alone = piece.starts_with(' ') || piece.trim().chars().all(|c| c.is_ascii_punctuation());
            match out.last_mut() {
                Some(w) if self.spaces && !alone => {
                    w.0 += &piece;
                    w.1 += n;
                }
                _ => out.push((piece, n)),
            }
        }
        out
    }

    fn time_words(&mut self, heard: &StorageView, segments: Vec<Segment>, at: usize, frames: usize) -> Result<Vec<Vec<Word>>> {
        let spoken = |s: &Segment| -> Vec<usize> { s.tokens.iter().copied().filter(|&t| t < self.end).collect() };
        let text: Vec<usize> = segments.iter().flat_map(&spoken).collect();
        let mut words = self.words(&text);
        if words.is_empty() {
            return Ok(vec![]);
        }
        let found = self.model.align(heard, &self.prompt_ids, std::slice::from_ref(&text), &[frames], 7)?;
        let found = found.into_iter().next().context("no times")?.alignments;
        // When each token begins, and when the last one ends.
        let mut begins: Vec<f64> = Vec::with_capacity(text.len() + 1);
        for (i, a) in found.iter().enumerate() {
            if i == 0 || found[i - 1].token_x != a.token_x {
                begins.push(a.frame_x as f64 * 0.02);
            }
        }
        let time = |i: usize| begins.get(i).or(begins.last()).copied().unwrap_or(0.0);
        let mut i = 0;
        let mut times: Vec<(f64, f64)> = words
            .iter()
            .map(|w| {
                let start = time(i);
                i += w.1;
                (start, time(i))
            })
            .collect();

        let usual = median(times.iter().map(|t| t.1 - t.0).filter(|d| *d > 0.0).collect()).min(0.7);
        let longest = 2.0 * usual;
        for i in 1..words.len() {
            if times[i].1 - times[i].0 > longest {
                if is_stop(&words[i].0) {
                    times[i].1 = times[i].0 + longest;
                } else if is_stop(&words[i - 1].0) {
                    times[i].0 = times[i].1 - longest;
                }
            }
        }
        attach_punctuation(&mut words);

        let offset = at as f64 / 100.0;
        let mut lines = Vec::new();
        let mut all = words.into_iter().zip(times);
        for s in &segments {
            let (mut left, mut line) = (spoken(s).len(), Vec::new());
            while left > 0 {
                let Some(((text, n), (a, b))) = all.next() else { break };
                left = left.saturating_sub(n);
                if !text.is_empty() {
                    line.push(Word { start: offset + a, end: offset + b, text });
                }
            }
            let (a, b) = (offset + s.start, offset + s.end);
            if !line.is_empty() {
                settle(&mut line, a, b, self.last, usual);
                self.last = line[line.len() - 1].end;
            }
            if b > a && line.iter().any(|w| !w.text.trim().is_empty()) {
                lines.push(line);
            }
        }
        Ok(lines)
    }
}

/// The first and the last word of a segment (from `a` to `b`) tend to spread over the silence around it.
fn settle(line: &mut [Word], a: f64, b: f64, last: f64, usual: f64) {
    let longest = 2.0 * usual;
    let length = |w: &Word| w.end - w.start;
    let pair = line.len() > 1 && line[1].end - line[0].start > 2.0 * longest;
    if line[0].end - last > 4.0 * usual && (length(&line[0]) > longest || pair) {
        if line.len() > 1 && length(&line[1]) > longest {
            let between = (line[1].end / 2.0).max(line[1].end - longest);
            line[0].end = between;
            line[1].start = between;
        }
        line[0].start = (line[0].end - longest).max(0.0);
    }
    if a < line[0].end && a - 0.5 > line[0].start {
        line[0].start = a.min(line[0].end - usual).max(0.0);
    }
    let w = line.len() - 1;
    if b > line[w].start && b + 0.5 < line[w].end {
        line[w].end = b.max(line[w].start + usual);
    }
}

pub fn is_stop(w: &str) -> bool {
    w.trim_end().ends_with(['.', '?', '!', '。', '？', '！', '؟', '।', '۔'])
}

/// Punctuation joins the word it belongs to, and leaves an empty text in its place so that the count of tokens holds.
fn attach_punctuation(words: &mut [(String, usize)]) {
    let only = |w: &str, set: &str| !w.trim().is_empty() && w.trim().chars().all(|c| set.contains(c));
    for i in (1..words.len()).rev() {
        let opens = words[i - 1].0.starts_with(' ') && only(&words[i - 1].0, "\"'“¿([{-");
        if opens {
            let w = std::mem::take(&mut words[i - 1].0);
            words[i].0.insert_str(0, &w);
        }
    }
    let mut to = 0;
    for i in 1..words.len() {
        let closes = !words[i].0.starts_with(' ') && only(&words[i].0, "\"'.。,，!！?？:：”)]}、…");
        if closes && !words[to].0.is_empty() && !words[to].0.ends_with(' ') {
            let w = std::mem::take(&mut words[i].0);
            words[to].0 += &w;
        } else if !words[i].0.is_empty() {
            to = i;
        }
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n => (v[n / 2] + v[(n - 1) / 2]) / 2.0,
    }
}

/// How many times smaller a text gets when compressed: a phrase that repeats forever, a lot.
fn repetition(text: &str) -> f32 {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
    let _ = z.write_all(text.as_bytes());
    text.len() as f32 / z.finish().map_or(1, |v| v.len()) as f32
}

/// The vocabulary writes every byte as a visible character, in the way GPT-2 began.
fn bytes_of_characters() -> HashMap<char, u8> {
    let visible = |b: u8| matches!(b, b'!'..=b'~' | 0xA1..=0xAC | 0xAE..=0xFF);
    let hidden = (0..=255u8).filter(|&b| !visible(b)).zip(256u32..).filter_map(|(b, c)| Some((char::from_u32(c)?, b)));
    (0..=255u8).filter(|&b| visible(b)).map(|b| (b as char, b)).chain(hidden).collect()
}

/// The spectrogram Whisper was trained on.
struct Mel {
    bands: usize,
    window: Vec<f32>,
    /// Cosines and sines of each bin, for half of the samples: the other half mirrors them.
    cos: Vec<f32>,
    sin: Vec<f32>,
    /// For each band, its first bin and its weights.
    filters: Vec<(usize, Vec<f32>)>,
}

impl Mel {
    fn new(bands: usize) -> Self {
        let angle = |k: usize, n: usize| TAU * ((k * n) % FFT) as f32 / FFT as f32;
        let table = |f: fn(f32) -> f32| (0..BINS).flat_map(|k| (0..=FFT / 2).map(move |n| f(angle(k, n)))).collect();
        // Slaney's scale: linear up to 1 kHz, logarithmic from there.
        let hertz = |m: f64| if m < 15.0 { m * 200.0 / 3.0 } else { 1000.0 * ((m - 15.0) * 6.4f64.ln() / 27.0).exp() };
        let top = 15.0 + (RATE as f64 / 2.0 / 1000.0).ln() * 27.0 / 6.4f64.ln();
        let edge = |i: usize| hertz(top * i as f64 / (bands + 1) as f64);
        let filters = (0..bands).map(|b| {
            let (low, mid, high) = (edge(b), edge(b + 1), edge(b + 2));
            let weight = |k: usize| {
                let f = k as f64 * RATE as f64 / FFT as f64;
                (((f - low) / (mid - low)).min((high - f) / (high - mid)).max(0.0) * 2.0 / (high - low)) as f32
            };
            let first = (0..BINS).find(|&k| weight(k) > 0.0).unwrap_or(0);
            (first, (first..BINS).map(weight).take_while(|w| *w > 0.0).collect())
        });
        Self {
            bands,
            window: (0..FFT).map(|n| 0.5 - 0.5 * angle(1, n).cos()).collect(),
            cos: table(f32::cos),
            sin: table(f32::sin),
            filters: filters.collect(),
        }
    }

    /// Bands by frames, with zeros after the last of the `frames`.
    fn log(&self, sound: &[f32], frames: usize, loudest: &mut f32) -> Vec<f32> {
        const HALF: usize = FFT / 2;
        let mut out = vec![0.0; self.bands * WINDOW];
        let mut power = [0.0f32; BINS];
        for t in 0..frames {
            let x = &sound[t * HOP..t * HOP + FFT];
            let at = |n: usize| x[n] * self.window[n];
            let (mut even, mut odd) = ([0.0f32; HALF + 1], [0.0f32; HALF + 1]);
            even[0] = at(0);
            even[HALF] = at(HALF);
            for n in 1..HALF {
                even[n] = at(n) + at(FFT - n);
                odd[n] = at(n) - at(FFT - n);
            }
            for (k, p) in power.iter_mut().enumerate() {
                let row = k * (HALF + 1)..(k + 1) * (HALF + 1);
                *p = dot(&even, &self.cos[row.clone()]).powi(2) + dot(&odd, &self.sin[row]).powi(2);
            }
            for (b, (first, weights)) in self.filters.iter().enumerate() {
                let v = dot(weights, &power[*first..]).max(1e-10).log10();
                *loudest = loudest.max(v);
                out[b * WINDOW + t] = v;
            }
        }
        for row in out.as_chunks_mut::<WINDOW>().0 {
            row[..frames].iter_mut().for_each(|v| *v = (v.max(*loudest - 8.0) + 4.0) / 4.0);
        }
        out
    }
}

/// In lanes, so that the compiler can use vector instructions.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let ((a, x), (b, y)) = (a[..n].as_chunks::<8>(), b[..n].as_chunks::<8>());
    let mut sum = [0.0f32; 8];
    for (a, b) in a.iter().zip(b) {
        for i in 0..8 {
            sum[i] += a[i] * b[i];
        }
    }
    sum.iter().sum::<f32>() + x.iter().zip(y).map(|(a, b)| a * b).sum::<f32>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrogram_peaks_where_the_tone_is() {
        let mel = Mel::new(128);
        let tone: Vec<f32> = (0..100 * HOP + 2 * AROUND).map(|i| (TAU * 1000.0 * i as f32 / RATE as f32).sin() * 0.5).collect();
        let mut loudest = f32::MIN;
        let m = mel.log(&tone, 100, &mut loudest);
        let band = (0..128).max_by(|&a, &b| m[a * WINDOW + 50].total_cmp(&m[b * WINDOW + 50])).unwrap();
        let (first, w) = &mel.filters[band];
        assert!((*first..first + w.len()).contains(&25), "1 kHz is bin 25, not in {first}+{}", w.len());
        // A sine of amplitude a, under a Hann window of n samples, has a power of (a·n/4)² in its bin.
        let weight = mel.filters.iter().map(|(f, w)| w.get(25usize.wrapping_sub(*f)).copied().unwrap_or(0.0)).fold(0.0, f32::max);
        assert!((loudest - (2500.0 * weight).log10()).abs() < 0.3, "{loudest}");
        assert!(m[100..WINDOW].iter().all(|v| *v == 0.0), "nothing after the end");
    }

    #[test]
    fn vocabulary_covers_every_byte() {
        let m = bytes_of_characters();
        assert_eq!(m.len(), 256);
        assert_eq!((m[&'Ġ'], m[&'A'], m[&'Ã']), (b' ', b'A', 0xC3));
    }

    #[test]
    fn punctuation_joins_its_word() {
        let mut w: Vec<(String, usize)> = [" ¿", "Qué", " tal", "?", " \"", "Bien", "\"", "."].map(|t| (t.to_string(), 1)).into();
        attach_punctuation(&mut w);
        assert_eq!(w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["", " ¿Qué", " tal?", "", "", " \"Bien\".", "", ""]);
        assert_eq!(w.len(), 8);
    }

    #[test]
    fn circles_compress() {
        assert!(repetition(&"la la la, ".repeat(40)) > CIRCLES);
        assert!(repetition("One of these days the ground will drop out from beneath your feet") < CIRCLES);
    }

    #[test]
    fn first_word_does_not_start_in_the_silence_before() {
        let w = |start, end, t: &str| Word { start, end, text: t.into() };
        let mut line = [w(10.0, 18.0, " Oh"), w(18.0, 18.3, " no")];
        settle(&mut line, 10.0, 18.3, 3.0, 0.3);
        assert!((line[0].start - 17.4).abs() < 1e-9 && line[0].end == 18.0, "{line:?}");
    }
}
