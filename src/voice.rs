//! Where a voice is heard, and in which of the two versions of the sound it is clearer.
use crate::listen::Sound;
use anyhow::Result;
use std::path::Path;
use tinyasr::{Vad, VadState};

/// Silero hears this many samples at a time (32 ms).
pub const CHUNK: usize = 512;
/// How much like speech a sound is, from 0 to 1: clear speech, and any voice at all.
pub const CLEAR: f32 = 0.3;
pub const FAINT: f32 = 0.1;
/// Chunks of clear speech (a minute) after which the choice between the two sounds is final.
const SETTLED: usize = 60 * 1000 / 32;

pub fn model(file: &Path) -> Result<Vad> {
    Vad::from_onnx(&std::fs::read(file)?).map_err(anyhow::Error::msg)
}

/// Silero over a sound that comes in pieces of any size.
pub struct Ear {
    state: VadState,
    rest: Vec<f32>,
    /// Chunks heard so far with clear speech, and with any voice.
    pub clear: usize,
    pub faint: usize,
}

impl Default for Ear {
    fn default() -> Self {
        Self { state: VadState::new(), rest: vec![], clear: 0, faint: 0 }
    }
}

impl Ear {
    /// Calls `each` with every chunk and how much it is like speech.
    pub fn hear(&mut self, vad: &Vad, pcm: &[f32], mut each: impl FnMut(&[f32], f32)) {
        self.rest.extend_from_slice(pcm);
        let (chunks, rest) = self.rest.as_chunks::<CHUNK>();
        for c in chunks {
            let p = vad.chunk(&mut self.state, c);
            self.clear += (p > CLEAR) as usize;
            self.faint += (p > FAINT) as usize;
            each(c, p);
        }
        self.rest = rest.to_vec();
    }
}

/// Bringing the voice forward assumes that it is in the middle of the stereo image, as it nearly always is. In a
/// recording where it is not, the same filter pushes it back, so the sound with more speech in it is the one to use.
pub struct Clearest {
    vad: Vad,
    plain: Ear,
    voice: Ear,
}

impl Clearest {
    pub fn new(vad: &Path) -> Result<Self> {
        Ok(Self { vad: model(vad)?, plain: Ear::default(), voice: Ear::default() })
    }

    pub fn hear(&mut self, s: &Sound) {
        if self.plain.clear.max(self.voice.clear) < SETTLED {
            self.plain.hear(&self.vad, &s.plain, |_, _| {});
            self.voice.hear(&self.vad, &s.voice, |_, _| {});
        }
    }

    pub fn of<'a>(&self, s: &'a Sound) -> &'a [f32] {
        if self.plain.clear > self.voice.clear {
            &s.plain
        } else {
            &s.voice
        }
    }
}
