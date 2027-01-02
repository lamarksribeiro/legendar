//! From audio to timed sentences: finds out which language is spoken, then transcribes with that language's model.
use crate::language;
use crate::media::{self, Input, RATE};
use crate::models::{manifest, Store};
use crate::voice::Clearest;
use anyhow::{anyhow, Context, Result};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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
    Finished,
    /// The audio ended without anyone speaking.
    NoSpeech,
    Failed(String),
}

pub struct Job {
    pub input: Input,
    /// Spoken language, when the person chose it.
    pub language: Option<String>,
    pub cancel: Arc<AtomicBool>,
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4)
}

pub fn run(store: &Store, job: Job, emit: &mut dyn FnMut(Event)) {
    let cancelled = || job.cancel.load(Ordering::Relaxed);
    match listen(store, &job, emit) {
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
    let mut audio = media::open(&job.input)?;
    let mut heard: Vec<Sound> = Vec::new();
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

    let bundle = manifest().speech_for(&language).ok_or_else(|| anyhow!("no speech model for “{language}”"))?;
    let file = store.speech(bundle, &mut |done, total| {
        emit(Event::Download { done, total });
        running()
    })?;
    emit(Event::Listening);
    let mut best = Clearest::new(&vad)?;
    let mut models = Models::load_file(file, vad).map_err(anyhow::Error::msg)?;
    models.set_threads(threads());
    models.soften_vad(VOICE.0, VOICE.1);
    // Bundles name script variants ("zh-Hans", "zh-Hant"); the first is the most used one.
    let code = models.langs().into_iter().find(|c| crate::langs::base(c) == language).context("language missing in model")?.to_string();
    let mut asr = Transcription::new(&models, &code, DEFAULT_BEAM).map_err(anyhow::Error::msg)?;

    let mut words: Vec<Word> = Vec::new();
    let mut spoke = false;
    let mut seconds = 0.0;
    heard.iter().for_each(|s| best.hear(s));
    let mut early = heard.into_iter();
    loop {
        if !running() {
            return Ok(true);
        }
        let sound = match early.next() {
            Some(s) => s,
            None => {
                let s = second(&mut audio)?;
                best.hear(&s);
                s
            }
        };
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
                    spoke |= flush(&mut words, emit);
                }
                let stop = w.text.trim_end().ends_with(['.', '?', '!', '…', '。', '？', '！', '؟', '।', '۔']);
                words.push(w);
                if stop {
                    spoke |= flush(&mut words, emit);
                }
            }
        }
        if end {
            spoke |= flush(&mut words, emit);
            return Ok(spoke);
        }
        emit(Event::Until((seconds - HOLD).max(0.0)));
    }
}

fn flush(words: &mut Vec<Word>, emit: &mut dyn FnMut(Event)) -> bool {
    let said = words.iter().any(|w| w.text.chars().any(char::is_alphanumeric));
    if said {
        let mut text = String::new();
        for w in words.iter() {
            if !w.join && !text.is_empty() {
                text.push(' ');
            }
            text.push_str(w.text.trim());
        }
        emit(Event::Sentence(Sentence { start: words[0].start as f64, end: words[words.len() - 1].end as f64, text }));
    }
    words.clear();
    said
}
