//! Lays sentences out as subtitles: at most two lines, split at the pace of the speech, written as SubRip.
use crate::listen::Sentence;
use anyhow::Result;
use std::fmt::Write as _;
use std::path::Path;

/// Columns per line, the usual limit for subtitles. An ideograph takes two.
pub const LINE: usize = 42;
/// How long a subtitle stays after the voice, and the least it is shown (seconds).
const LINGER: f64 = 0.4;
const SHORTEST: f64 = 1.2;

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0x9FFF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0x20000..=0x3FFFF)
}

pub fn width(s: &str) -> usize {
    s.chars().map(|c| 1 + wide(c) as usize).sum()
}

/// Where a line may break: words with the space before them, or single characters in scripts without spaces.
fn atoms(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        let lead = if out.is_empty() { "" } else { " " };
        if w.chars().any(|c| wide(c) || ('\u{0E00}'..='\u{0EFF}').contains(&c)) && width(w) > LINE / 2 {
            for (i, c) in w.chars().enumerate() {
                // Punctuation and combining marks stay with what they follow.
                if i > 0 && !c.is_alphanumeric() {
                    if let Some(l) = out.last_mut() {
                        l.push(c);
                        continue;
                    }
                }
                out.push(if i == 0 { format!("{lead}{c}") } else { c.into() });
            }
        } else {
            out.push(format!("{lead}{w}"));
        }
    }
    out
}

/// Splits into `n` parts of similar width, after punctuation when there is some near the ideal place.
fn balance(text: &str, n: usize) -> Vec<String> {
    let atoms = atoms(text);
    let total: usize = atoms.iter().map(|a| width(a)).sum();
    let goal = total as f64 / n as f64;
    let mut parts = Vec::new();
    let mut from = 0;
    for k in 1..n {
        let ideal = goal * k as f64;
        let mut at = atoms[..from].iter().map(|a| width(a)).sum::<usize>() as f64;
        let mut best = (f64::INFINITY, from);
        for (i, a) in atoms.iter().enumerate().skip(from).take(atoms.len().saturating_sub(from + 1)) {
            at += width(a) as f64;
            let pause = a.ends_with([',', ';', ':', '.', '!', '?', '…', '、', '。', '，', '！', '？', '،', '؛']);
            let cost = (at - ideal).abs() - if pause { goal * 0.25 } else { 0.0 };
            if cost < best.0 {
                best = (cost, i + 1);
            }
        }
        parts.push(atoms[from..best.1].concat());
        from = best.1;
    }
    parts.push(atoms[from..].concat());
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// Subtitles for a sentence whose text (translated or not) is `text`.
pub fn lay_out(s: &Sentence, text: &str) -> Vec<Cue> {
    let parts = balance(text, width(text).div_ceil(2 * LINE).max(1));
    let total = parts.iter().map(|p| width(p)).sum::<usize>().max(1) as f64;
    let mut at = s.start;
    parts
        .into_iter()
        .map(|p| {
            let start = at;
            at += (s.end - s.start) * width(&p) as f64 / total;
            let text = if width(&p) > LINE { balance(&p, 2).join("\n") } else { p };
            Cue { start, end: (at + LINGER).max(start + SHORTEST), text }
        })
        .collect()
}

fn stamp(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// `cues` in order of start. None overlaps the next.
pub fn srt(cues: &[Cue]) -> String {
    let mut out = String::new();
    for (i, c) in cues.iter().enumerate() {
        let end = cues.get(i + 1).map_or(c.end, |n| c.end.min(n.start - 0.02)).max(c.start + 0.1);
        let _ = write!(out, "{}\n{} --> {}\n{}\n\n", i + 1, stamp(c.start), stamp(end), c.text);
    }
    out
}

/// Replaces the file in one step, so a reader never sees half of it.
pub fn write(path: &Path, cues: &[Cue]) -> Result<()> {
    let tmp = path.with_extension("srt.new");
    // mpv refuses a subtitle file without a single entry.
    let body = if cues.is_empty() { "1\n00:00:00,000 --> 00:00:00,001\n \n".into() } else { srt(cues) };
    std::fs::write(&tmp, body)?;
    Ok(std::fs::rename(tmp, path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(start: f64, end: f64) -> Sentence {
        Sentence { start, end, text: String::new() }
    }

    #[test]
    fn short_text_is_one_line() {
        let c = lay_out(&s(1.0, 1.5), "Olá, mundo.");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text, "Olá, mundo.");
        assert!((c[0].end - 2.2).abs() < 1e-9, "shown long enough to read");
    }

    #[test]
    fn long_text_fits_and_keeps_every_word() {
        let t = "Estou tendo pesadelos em que sou perseguido por garras robóticas gigantes, e quando acordo não consigo mais lembrar por que fui embora daquele lugar em primeiro lugar.";
        let c = lay_out(&s(10.0, 20.0), t);
        assert!(c.len() >= 2);
        for q in &c {
            assert!(q.text.lines().count() <= 2 && q.text.lines().all(|l| width(l) <= LINE + 12), "{:?}", q.text);
        }
        assert_eq!(c.iter().map(|q| q.text.replace('\n', " ")).collect::<Vec<_>>().join(" "), t);
        assert!(c.windows(2).all(|w| w[0].start < w[1].start));
    }

    #[test]
    fn breaks_scripts_without_spaces() {
        let t = "これは長い日本語の文章で、空白がないので、文字の間で改行しなければなりません。そうしないと画面からはみ出してしまいます。";
        let c = lay_out(&s(0.0, 9.0), t);
        assert!(c.iter().all(|q| q.text.lines().all(|l| width(l) <= LINE + 12)), "{c:?}");
        assert_eq!(c.iter().map(|q| q.text.replace('\n', "")).collect::<String>(), t);
        assert!(!c.iter().any(|q| q.text.lines().any(|l| l.starts_with(['、', '。']))));
    }

    #[test]
    fn breaks_after_punctuation() {
        let c = lay_out(&s(0.0, 4.0), "Temos que seguir nossas paixões, e eu só quero ser incrível no espaço.");
        assert_eq!(c[0].text, "Temos que seguir nossas paixões,\ne eu só quero ser incrível no espaço.");
    }

    #[test]
    fn writes_subrip_without_overlap() {
        let c = |a, b, t: &str| Cue { start: a, end: b, text: t.into() };
        let out = srt(&[c(1.0, 5.0, "a"), c(3661.5, 3663.0, "b")]);
        assert_eq!(out, "1\n00:00:01,000 --> 00:00:05,000\na\n\n2\n01:01:01,500 --> 01:01:03,000\nb\n\n");
        assert!(srt(&[c(1.0, 5.0, "a"), c(3.0, 4.0, "b")]).contains("--> 00:00:02,980"));
    }

    #[test]
    fn empty_text_makes_no_cue() {
        assert!(lay_out(&s(0.0, 1.0), "  ").is_empty());
    }
}
