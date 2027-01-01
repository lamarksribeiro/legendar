//! From audio to timed sentences: finds out which language is spoken, then transcribes with that language's model.
use crate::media::{self, Input, RATE};
use crate::models::{manifest, Store};
use anyhow::{anyhow, Context, Result};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tinyasr::{lid, Models, Transcription, Word, DEFAULT_BEAM};

/// The recognizer may hold up to this much audio (seconds) before it gives out a sentence.
const HOLD: f64 = 20.0;
/// Speech (seconds) that is enough to tell the language, and to settle for an unsure answer.
const ENOUGH: usize = 8;
const PLENTY: usize = 25;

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

/// One second of audio at a time; empty at the end.
fn second(audio: &mut media::Audio) -> Result<Vec<f32>> {
    let mut buf = vec![0u8; RATE * 2];
    let mut n = 0;
    while n < buf.len() {
        match audio.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(buf[..n].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32768.0).collect())
}

fn listen(store: &Store, job: &Job, emit: &mut dyn FnMut(Event)) -> Result<bool> {
    let running = || !job.cancel.load(Ordering::Relaxed);
    let mut audio = media::open(&job.input)?;
    let mut heard: Vec<f32> = Vec::new();
    let vad = store.vad(&mut |_, _| running())?;

    let told = || job.input.found.as_ref()?.language.clone().filter(|l| manifest().speech_for(l).is_some());
    let language = match job.language.clone().or_else(told) {
        Some(l) => l,
        None => {
            let file = store.language_id(&mut |done, total| {
                emit(Event::Download { done, total });
                running()
            })?;
            emit(Event::Listening);
            let mut id = lid::Model::from_file(file).map_err(anyhow::Error::msg)?;
            id.set_vad(&std::fs::read(&vad)?).map_err(anyhow::Error::msg)?;
            match identify(&id, &mut audio, &mut heard, &running)? {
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
    let mut models = Models::load_file(file, vad).map_err(anyhow::Error::msg)?;
    models.set_threads(threads());
    // Bundles name script variants ("zh-Hans", "zh-Hant"); the first is the most used one.
    let code = models.langs().into_iter().find(|c| crate::langs::base(c) == language).context("language missing in model")?.to_string();
    let mut asr = Transcription::new(&models, &code, DEFAULT_BEAM).map_err(anyhow::Error::msg)?;

    let mut words: Vec<Word> = Vec::new();
    let mut spoke = false;
    let mut seconds = 0.0;
    let mut early = heard.chunks(RATE);
    loop {
        if !running() {
            return Ok(true);
        }
        let live;
        let pcm = match early.next() {
            Some(c) => c,
            None => {
                live = second(&mut audio)?;
                &live
            }
        };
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

/// Listens until it is sure of the language. `None`: the audio ended and nobody spoke.
fn identify(id: &lid::Model, audio: &mut media::Audio, heard: &mut Vec<f32>, running: &dyn Fn() -> bool) -> Result<Option<String>> {
    let known = manifest().spoken();
    let mut speech = Vec::new();
    let mut checked = 0;
    loop {
        let pcm = second(audio)?;
        let end = pcm.is_empty();
        heard.extend(pcm);
        if end || heard.len() - checked >= 10 * RATE {
            speech.extend(id.speech(&heard[checked..]).unwrap_or_default());
            checked = heard.len();
            if speech.len() >= ENOUGH * RATE || (end && !speech.is_empty()) {
                if let Some((l, sure)) = id.detect(&speech, &known) {
                    if sure > 0.6 || end || speech.len() >= PLENTY * RATE {
                        return Ok(Some(l));
                    }
                }
            }
        }
        if end || !running() {
            return Ok(None);
        }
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
