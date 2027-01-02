//! Which language is spoken.
//!
//! A small model settles most videos with the first words. Songs, and voices under noise, leave it guessing: then a
//! larger one listens to more of them, and every stretch counts for as much as the model is sure of it.
use crate::langs;
use crate::listen::{threads, Event, Sound};
use crate::media::RATE;
use crate::models::{manifest, Store};
use anyhow::{ensure, Context, Result};
use ct2rs::{ComputeType, Config};
use std::path::Path;
use tinyasr::{lid, Vad, VadState};

/// Clear speech (samples) the small model hears at first, and once more if it was not sure; and how sure it has to be.
const WORDS: [usize; 2] = [8 * RATE, 16 * RATE];
const SURE: f32 = 0.7;
/// The larger model hears the sound as it is, this much at a time. Stretches without a voice are left out.
const STRETCH: usize = 10 * RATE;
/// After this many stretches with a voice but hardly any clear speech, it is probably a song.
const SONG: usize = 3;
/// How far ahead of the others a language has to be to win before all the votes are in.
const LEAD: f32 = 2.0;
const VOTES: usize = 12;
/// How much like speech a sound is, from 0 to 1: clear speech, and any voice at all.
const CLEAR: f32 = 0.3;
const FAINT: f32 = 0.1;
/// Silero hears this many samples at a time.
const CHUNK: usize = 512;

/// Listens until it is sure. `next` gives the sound, and nothing at the end. `None`: nobody spoke, or `running` said stop.
pub fn identify(
    store: &Store,
    vad: &Path,
    next: &mut dyn FnMut() -> Result<Sound>,
    running: &dyn Fn() -> bool,
    emit: &mut dyn FnMut(Event),
) -> Result<Option<String>> {
    let file = store.language_id(&mut |done, total| {
        emit(Event::Download { done, total });
        running()
    })?;
    emit(Event::Listening);
    let small = lid::Model::from_file(file).map_err(anyhow::Error::msg)?;
    let vad = Vad::from_onnx(&std::fs::read(vad)?).map_err(anyhow::Error::msg)?;
    let (mut plain, mut voice) = (Ear::default(), Ear::default());
    let (mut words, mut stretch, mut waiting) = (Vec::new(), Vec::new(), Vec::new());
    // Once the small model has given up: the larger one, or nothing if it could not be had.
    let mut large: Option<Option<Large>> = None;
    let mut votes = Votes::default();
    let mut guess = None;
    let mut asked = 0;
    while running() {
        let sound = next()?;
        let end = sound.plain.is_empty();
        plain.hear(&vad, &sound.plain, |chunk, p| {
            if p > CLEAR {
                words.extend_from_slice(chunk);
            }
        });
        voice.hear(&vad, &sound.voice, |_, _| {});
        stretch.extend(sound.plain);
        if stretch.len() >= STRETCH || end {
            let (a, b) = (std::mem::take(&mut plain.faint), std::mem::take(&mut voice.faint));
            let stretch = std::mem::take(&mut stretch);
            if a.max(b) * CHUNK * 20 > stretch.len() {
                waiting.push(stretch);
            }
        }
        let last = waiting.len() >= SONG || end;
        if large.is_none() && (last || words.len() >= WORDS[asked.min(1)]) {
            asked += 1;
            if !words.is_empty() {
                let heard = ask_small(&small, &words);
                if let Some(l) = heard.first().filter(|h| h.1 > SURE).and_then(|h| known(&h.0)) {
                    return Ok(Some(l));
                }
                guess = heard.iter().find_map(|h| known(&h.0));
            }
            if !waiting.is_empty() && (last || asked >= WORDS.len()) {
                // Without it (no network, say) the small one goes on, and its votes count just the same.
                large = Some(Large::open(store, running, emit).ok());
                emit(Event::Listening);
            }
        }
        if let Some(large) = &large {
            for x in waiting.drain(..) {
                if !running() {
                    return Ok(None);
                }
                let heard = large.as_ref().and_then(|l| l.ask(&small, &x).ok());
                votes.add(heard.unwrap_or_else(|| ask_small(&small, &x)));
                if votes.lead() >= LEAD || votes.count == VOTES {
                    return Ok(votes.winner());
                }
            }
        }
        if end {
            return Ok(votes.winner().or(guess));
        }
    }
    Ok(None)
}

/// Silero over a sound that comes in pieces of any size.
struct Ear {
    state: VadState,
    rest: Vec<f32>,
    /// Chunks with some voice in them, until someone takes the count.
    faint: usize,
}

impl Default for Ear {
    fn default() -> Self {
        Self { state: VadState::new(), rest: vec![], faint: 0 }
    }
}

impl Ear {
    /// Calls `each` with every chunk and how much it is like speech.
    fn hear(&mut self, vad: &Vad, pcm: &[f32], mut each: impl FnMut(&[f32], f32)) {
        self.rest.extend_from_slice(pcm);
        let (chunks, rest) = self.rest.as_chunks::<CHUNK>();
        for c in chunks {
            let p = vad.chunk(&mut self.state, c);
            self.faint += (p > FAINT) as usize;
            each(c, p);
        }
        self.rest = rest.to_vec();
    }
}

/// The languages the small model hears, the likeliest first. “other” is one of them.
fn ask_small(model: &lid::Model, x: &[f32]) -> Vec<(String, f32)> {
    let probs = model.restrict(&model.predict(x, lid::Mode::Fast), &manifest().spoken());
    model.top(&probs, 5).into_iter().map(|(l, p)| (l.into(), p)).collect()
}

struct Large(ct2rs_sys::Whisper);

impl Large {
    fn open(store: &Store, running: &dyn Fn() -> bool, emit: &mut dyn FnMut(Event)) -> Result<Self> {
        let dir = store.language_id_large(&mut |done, total| {
            emit(Event::Download { done, total });
            running()
        })?;
        let cfg = Config { compute_type: ComputeType::INT8, num_threads_per_replica: threads(), ..Default::default() };
        let model = ct2rs_sys::Whisper::new(dir, cfg)?;
        ensure!(model.n_mels() == 80, "unexpected model");
        Ok(Self(model))
    }

    fn ask(&self, small: &lid::Model, x: &[f32]) -> Result<Vec<(String, f32)>> {
        // Both models descend from Whisper and take the same spectrogram.
        let mut mel = small.log_mel_30s(x);
        let shape = [1, 80, mel.len() / 80];
        let found = self.0.detect_language(&ct2rs_sys::StorageView::new(&shape, &mut mel, Default::default())?)?;
        let found = found.into_iter().next().context("no answer")?;
        Ok(found.into_iter().map(|d| (d.language.trim_matches(['<', '|', '>']).into(), d.probability)).collect())
    }
}

/// Our code for what a model heard, if we can write it.
fn known(l: &str) -> Option<String> {
    let l = match langs::base(l) {
        "nn" | "nb" => "no",
        l => l,
    };
    manifest().speech_for(l).map(|_| l.into())
}

#[derive(Default)]
struct Votes {
    count: usize,
    sums: Vec<(String, f32)>,
}

impl Votes {
    fn add(&mut self, heard: Vec<(String, f32)>) {
        self.count += 1;
        for (l, p) in heard.into_iter().filter_map(|(l, p)| Some((known(&l)?, p))) {
            match self.sums.iter_mut().find(|s| s.0 == l) {
                Some(s) => s.1 += p,
                None => self.sums.push((l, p)),
            }
        }
        self.sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    }

    fn lead(&self) -> f32 {
        let at = |i: usize| self.sums.get(i).map_or(0.0, |s| s.1);
        at(0) - at(1)
    }

    fn winner(&self) -> Option<String> {
        self.sums.first().map(|s| s.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(l: &[(&str, f32)]) -> Vec<(String, f32)> {
        l.iter().map(|(l, p)| (l.to_string(), *p)).collect()
    }

    #[test]
    fn sure_votes_outweigh_guesses() {
        let mut v = Votes::default();
        assert_eq!(v.winner(), None);
        v.add(heard(&[("en", 0.3), ("ko", 0.2)]));
        v.add(heard(&[("en", 0.25), ("pt", 0.2)]));
        assert_eq!(v.winner().as_deref(), Some("en"));
        v.add(heard(&[("pt", 0.97)]));
        assert_eq!(v.winner().as_deref(), Some("pt"));
        assert!(v.lead() < LEAD);
        v.add(heard(&[("pt", 0.98)]));
        v.add(heard(&[("pt", 0.9)]));
        assert!(v.lead() >= LEAD);
        assert_eq!(v.count, 5);
    }

    #[test]
    fn counts_only_what_can_be_written() {
        let mut v = Votes::default();
        v.add(heard(&[("other", 0.6), ("jw", 0.2), ("nn", 0.1), ("no", 0.1)]));
        assert_eq!(v.winner().as_deref(), Some("no"));
        assert!((v.lead() - 0.2).abs() < 1e-6);
        assert_eq!(known("ku-Kurmanji").as_deref(), Some("ku"));
    }

    #[test]
    #[ignore = "downloads models"]
    fn both_models_hear_french() {
        let store = Store::open().unwrap();
        let input = crate::media::Input { url: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fr.mkv").into(), ..Default::default() };
        let mut audio = crate::media::open(&input).unwrap();
        let mut x = Vec::new();
        while x.len() < WORDS[0] {
            x.extend(crate::listen::second(&mut audio).unwrap().plain);
        }
        let small = lid::Model::from_file(store.language_id(&mut |_, _| true).unwrap()).unwrap();
        let large = Large::open(&store, &|| true, &mut |_| {}).unwrap();
        for heard in [ask_small(&small, &x), large.ask(&small, &x).unwrap()] {
            assert!(heard[0].0 == "fr" && heard[0].1 > SURE, "{heard:?}");
        }
    }
}
