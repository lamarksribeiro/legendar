//! Whether a recording is a song, from the sound alone: how even it is, whether it has a beat that comes back, and
//! whether notes are held. Speech has pauses, no beat, and a pitch that never stays.
use crate::listen::second;
use crate::media::{self, Input, RATE};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// It is judged in stretches of this many seconds, and by the middle one of up to this many of them: a film has songs
/// in it too, most of all at the beginning and at the end.
const STRETCH: usize = 20;
const STRETCHES: usize = 15;
/// Files are read in this many places at a time.
const READERS: usize = 3;

/// Learned from 52 recordings, songs of every kind and speech with and without music under it. Above zero it is more
/// likely a song; the limit is a little lower because opera and jazz are close to it, and because for a song the small
/// models lose more than the larger one does for a film.
const WEIGHTS: [f32; 3] = [-5.3614, 8.5651, 18.6117];
const BASE: f32 = -2.2061;
const LIMIT: f32 = -0.05;

/// Samples in a frame, from one to the next, and frequencies in it.
const FRAME: usize = 512;
const HOP: usize = 256;
const BINS: usize = FRAME / 2 + 1;

pub enum Judge {
    /// Stretches from all over a file, heard on the side. Dropping it stops them.
    File { answer: Receiver<bool>, stop: Arc<AtomicBool> },
    /// What comes through the network, as it comes.
    Stream { rest: Vec<f32>, heard: usize, scores: Vec<f32> },
}

impl Judge {
    pub fn new(input: &Input) -> Self {
        if input.page.is_some() || !Path::new(&input.url).is_file() {
            return Self::Stream { rest: vec![], heard: 0, scores: vec![] };
        }
        let (tx, answer) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (input, stopped) = (input.clone(), stop.clone());
        std::thread::spawn(move || {
            let _ = tx.send(is_song(all_over(input, &stopped)));
        });
        Self::File { answer, stop }
    }

    /// The sound as recorded, in order.
    pub fn hear(&mut self, pcm: &[f32]) {
        if let Self::Stream { rest, heard, scores } = self {
            rest.extend_from_slice(pcm);
            if rest.len() >= STRETCH * RATE {
                *heard += 1;
                scores.extend(score(&rest[..STRETCH * RATE]));
                rest.drain(..STRETCH * RATE);
            }
        }
    }

    /// `None`: too early to tell. At the `end` of the sound there is always an answer.
    pub fn verdict(&mut self, end: bool) -> Option<bool> {
        match self {
            Self::File { answer, .. } if end => Some(answer.recv().unwrap_or(false)),
            Self::File { answer, .. } => match answer.try_recv() {
                Err(TryRecvError::Empty) => None,
                answer => Some(answer.unwrap_or(false)),
            },
            Self::Stream { heard, scores, .. } => (end || *heard >= STRETCHES).then(|| is_song(std::mem::take(scores))),
        }
    }
}

impl Drop for Judge {
    fn drop(&mut self) {
        if let Self::File { stop, .. } = self {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

fn is_song(mut scores: Vec<f32>) -> bool {
    !scores.is_empty() && median(&mut scores) > LIMIT
}

/// The scores of stretches at the same distance from each other.
fn all_over(mut input: Input, stop: &AtomicBool) -> Vec<f32> {
    let Some(length) = media::length(&input.url) else { return vec![] };
    input.channels = input.channels.or_else(|| Some(media::channels(&input.url, None)));
    let count = ((length / STRETCH as f64) as usize).min(STRETCHES);
    let apart = (length - STRETCH as f64) / (count.max(2) - 1) as f64;
    let (next, scores) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let read = |i: usize| {
        let from = i as f64 * apart;
        let mut audio = media::open(&input, from, from + STRETCH as f64).ok()?;
        let mut pcm = Vec::with_capacity(STRETCH * RATE);
        while !stop.load(Ordering::Relaxed) {
            let s = second(&mut audio).ok()?.plain;
            if s.is_empty() {
                break;
            }
            pcm.extend(s);
        }
        // The last one may come out a little short.
        (pcm.len() > STRETCH * RATE / 2).then(|| score(&pcm))?
    };
    std::thread::scope(|s| {
        for _ in 0..READERS {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count || stop.load(Ordering::Relaxed) {
                    return;
                }
                let score = read(i);
                scores.lock().unwrap().extend(score);
            });
        }
    });
    scores.into_inner().unwrap()
}

/// How much a stretch is like a song; `None` for silence.
fn score(pcm: &[f32]) -> Option<f32> {
    let [quiet, beat, held] = measure(pcm)?;
    Some(WEIGHTS[0] * quiet + WEIGHTS[1] * beat + WEIGHTS[2] * held + BASE)
}

/// The part of the time that is quiet, how well the sound repeats itself after 1.2 to 5 seconds, and the part of its
/// tones that stay where they are for 0.14 s.
fn measure(pcm: &[f32]) -> Option<[f32; 3]> {
    const AFTER: std::ops::Range<usize> = 75..312;
    const TONES: std::ops::Range<usize> = 6..130;
    const HELD: usize = 9;
    let frames = || pcm.windows(FRAME).step_by(HOP);
    let count = frames().count();
    if count <= AFTER.end {
        return None;
    }

    let loud: Vec<f32> = frames().map(|f| (f.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).sqrt()).collect();
    let usual = loud.iter().sum::<f32>() / count as f32;
    if usual < 1e-3 {
        return None;
    }
    let quiet = loud.iter().filter(|l| **l < usual / 2.0).count() as f32 / count as f32;

    let fourier = Fourier::new();
    let mut before: Option<Vec<f32>> = None;
    let mut attacks = Vec::with_capacity(count);
    // For how many frames there has been a tone at each frequency.
    let mut since = [0; TONES.end];
    let (mut tones, mut held) = (0usize, 0usize);
    for frame in frames() {
        let now = fourier.of(frame);
        let middle = median(&mut now[TONES].to_vec());
        for k in TONES.start + 1..TONES.end - 1 {
            let tone = now[k] > now[k - 1] && now[k] > now[k + 1] && now[k] > 4.0 * middle;
            since[k] = if tone { since[k] + 1 } else { 0 };
            tones += tone as usize;
            held += (since[k] >= HELD) as usize;
        }
        let now: Vec<f32> = now.iter().map(|x| (x + 1e-2).ln()).collect();
        if let Some(before) = before {
            attacks.push(now.iter().zip(&before).map(|(a, b)| (a - b).max(0.0)).sum::<f32>());
        }
        before = Some(now);
    }

    let usual = attacks.iter().sum::<f32>() / attacks.len() as f32;
    attacks.iter_mut().for_each(|a| *a -= usual);
    let alike = |after: usize| attacks.iter().zip(&attacks[after..]).map(|(a, b)| a * b).sum::<f32>();
    let beat = AFTER.map(alike).fold(f32::MIN, f32::max) / (alike(0) + 1e-9);
    Some([quiet, beat, held as f32 / tones.max(1) as f32])
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_unstable_by(f32::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
}

/// How much of each frequency there is in a frame.
struct Fourier {
    window: Vec<f32>,
    /// Cosine and sine of each part of the circle.
    circle: Vec<(f32, f32)>,
}

impl Fourier {
    fn new() -> Self {
        let angle = |i: usize, n: usize| std::f32::consts::TAU * i as f32 / n as f32;
        Self {
            window: (0..FRAME).map(|i| 0.5 - 0.5 * angle(i, FRAME - 1).cos()).collect(),
            circle: (0..FRAME / 2).map(|i| angle(i, FRAME)).map(|a| (a.cos(), -a.sin())).collect(),
        }
    }

    fn of(&self, frame: &[f32]) -> Vec<f32> {
        let bits = FRAME.trailing_zeros();
        let mut v: Vec<(f32, f32)> =
            (0..FRAME).map(|i| i.reverse_bits() >> (usize::BITS - bits)).map(|i| (frame[i] * self.window[i], 0.0)).collect();
        let mut half = 1;
        while half < FRAME {
            for block in v.chunks_exact_mut(half * 2) {
                let (low, high) = block.split_at_mut(half);
                for (i, (a, b)) in low.iter_mut().zip(high).enumerate() {
                    let (c, s) = self.circle[i * (FRAME / 2 / half)];
                    let turned = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                    *b = (a.0 - turned.0, a.1 - turned.1);
                    *a = (a.0 + turned.0, a.1 + turned.1);
                }
            }
            half *= 2;
        }
        v[..BINS].iter().map(|(a, b)| a.hypot(*b)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// A chord that is struck again every half a second.
    fn tune() -> Vec<f32> {
        let notes = [[220.0, 277.2, 329.6], [196.0, 246.9, 293.7]];
        let at = |i: usize| {
            let t = i as f32 / RATE as f32;
            let since = t % 0.5;
            notes[(t / 2.0) as usize % 2].iter().map(|f| (TAU * f * t).sin()).sum::<f32>() * 0.1 * (-2.0 * since).exp()
        };
        (0..STRETCH * RATE).map(at).collect()
    }

    /// Syllables of a pitch that glides, of any length, with pauses between them.
    fn talk() -> Vec<f32> {
        let mut seed = 1u32;
        let mut any = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 65536.0
        };
        let (mut out, mut phase) = (Vec::new(), 0.0);
        while out.len() < STRETCH * RATE {
            let (length, from, to) = (0.08 + 0.2 * any(), 110.0 + 80.0 * any(), 110.0 + 80.0 * any());
            let n = (length * RATE as f32) as usize;
            for i in 0..n {
                let part = i as f32 / n as f32;
                phase += TAU * (from + (to - from) * part) / RATE as f32;
                out.push((1..12).map(|h| (phase * h as f32).sin() / h as f32).sum::<f32>() * 0.1 * (part * TAU / 2.0).sin());
            }
            let pause = if any() < 0.3 { 0.3 + any() } else { 0.05 * any() };
            out.resize(out.len() + (pause * RATE as f32) as usize, 0.0);
        }
        out.truncate(STRETCH * RATE);
        out
    }

    #[test]
    fn finds_the_tone() {
        let x: Vec<f32> = (0..FRAME).map(|i| (TAU * 40.0 * i as f32 / FRAME as f32).sin()).collect();
        let f = Fourier::new().of(&x);
        let loudest = (0..BINS).max_by(|a, b| f[*a].total_cmp(&f[*b])).unwrap();
        assert!(loudest == 40 && (f[40] - FRAME as f32 / 4.0).abs() < 1.0 && f[100] < 0.1, "{loudest} {}", f[40]);
    }

    #[test]
    fn tells_a_tune_from_talk() {
        let (tune, talk) = (score(&tune()).unwrap(), score(&talk()).unwrap());
        assert!(tune > 3.0 && talk < -1.0, "{tune} {talk}");
        assert_eq!(score(&vec![0.0; STRETCH * RATE]), None);
    }

    #[test]
    fn a_film_may_begin_with_a_song() {
        let stream = || Judge::new(&Input { url: "https://example.com/a.mp4".into(), ..Default::default() });
        let (tune, talk) = (tune(), talk());
        let hear = |j: &mut Judge, x: &[f32], times: usize| {
            let mut early = None;
            for second in (0..times).flat_map(|_| x.chunks(RATE)) {
                j.hear(second);
                early = early.or(j.verdict(false));
            }
            early
        };
        let mut film = stream();
        assert_eq!(hear(&mut film, &tune, 6), None, "too early to tell");
        assert_eq!(hear(&mut film, &talk, 9), Some(false));
        let mut song = stream();
        assert_eq!(hear(&mut song, &tune, 3), None);
        assert_eq!(song.verdict(true), Some(true));
        assert_eq!(stream().verdict(true), Some(false), "hardly any sound");
    }

    #[test]
    #[ignore = "needs ffmpeg"]
    fn judges_a_file() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fr.mkv");
        let mut judge = Judge::new(&Input { url: file.into(), ..Default::default() });
        assert!(matches!(judge, Judge::File { .. }));
        assert_eq!(judge.verdict(true), Some(false));
    }
}
