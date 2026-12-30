//! Translation on the CPU with int8 models: Opus-MT for the pairs it does best, SMaLL-100 for everything else.
use crate::models::{manifest, Pack, Store};
use crate::{langs, listen::threads};
use anyhow::{anyhow, Context, Result};
use ct2rs::{ComputeType, Config, Tokenizer, TranslationOptions, Translator};
use sentencepiece::SentencePieceProcessor as Pieces;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

pub enum Command {
    Translate(Batch),
    /// Nothing left to translate: give the memory back.
    Unload,
}

pub struct Batch {
    /// Goes back with the answer, to tell a stale one.
    pub turn: u64,
    pub source: String,
    pub target: String,
    pub items: Vec<(usize, String)>,
}

pub enum Event {
    Download { done: u64, total: u64 },
    Done { turn: u64, items: Vec<(usize, String)> },
    Failed { turn: u64, error: String },
}

struct Spm {
    source: Pieces,
    /// `None`: the same as `source`.
    target: Option<Pieces>,
    eos: bool,
}

impl Tokenizer for Spm {
    fn encode(&self, text: &str) -> Result<Vec<String>> {
        // The models were trained on plain punctuation.
        let text = text.replace('…', "...").replace(['’', '‘'], "'").replace(['“', '”'], "\"");
        let mut v: Vec<String> = self.source.encode(&text)?.into_iter().map(|p| p.piece).collect();
        if self.eos {
            v.push("</s>".into());
        }
        Ok(v)
    }

    fn decode(&self, tokens: Vec<String>) -> Result<String> {
        let special = |t: &str| matches!(t, "</s>" | "<s>" | "<pad>" | "<unk>") || (t.starts_with("__") && t.ends_with("__"));
        let t: Vec<String> = tokens.into_iter().filter(|t| !special(t)).collect();
        self.target.as_ref().unwrap_or(&self.source).decode_pieces(&t).map_err(|e| anyhow!("{e}"))
    }
}

struct Loaded {
    pack: &'static str,
    model: Translator<Spm>,
}

impl Loaded {
    fn new(pack: &'static Pack, dir: &Path) -> Result<Self> {
        let open = |f: &str| Pieces::open(dir.join(f)).with_context(|| format!("cannot read {f}"));
        let (source, target) =
            if pack.source.is_some() { (open("source.spm")?, Some(open("target.spm")?)) } else { (open("sentencepiece.bpe.model")?, None) };
        // Some conversions append the end token themselves, and say so.
        let config: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("config.json"))?)?;
        let eos = config["add_source_eos"] != true;
        let cfg = Config { compute_type: ComputeType::INT8, num_threads_per_replica: threads(), ..Default::default() };
        Ok(Self { pack: &pack.id, model: Translator::with_tokenizer(dir, Spm { source, target, eos }, &cfg)? })
    }

    fn translate(&self, pack: &Pack, target: &str, texts: &[&str]) -> Result<Vec<String>> {
        let lead = match (&pack.tag, &pack.target) {
            (Some(tag), _) => vec![tag.clone()],
            (None, Some(_)) => vec![],
            (None, None) => vec![format!("__{}__", langs::base(target))],
        };
        let options = TranslationOptions::<String, String> { beam_size: 4, max_decoding_length: 256, ..Default::default() };
        let out = self.model.translate_batch_with_source_prefix(texts, &vec![lead; texts.len()], &options, None)?;
        Ok(out.into_iter().map(|(t, _)| tidy(&t)).collect())
    }
}

/// Removes an opening quote that never closes, a habit of the universal model.
fn tidy(t: &str) -> String {
    let t = t.trim();
    match t.strip_prefix(['“', '"', '„', '«']) {
        Some(r) if !r.contains(['”', '"', '“', '»']) => r.trim_start().into(),
        _ => t.into(),
    }
}

/// Starts the translator thread. `current` is the turn whose answers still matter: a download for another one stops.
pub fn start(store: Arc<Store>, current: Arc<AtomicU64>, mut emit: impl FnMut(Event) + Send + 'static) -> Sender<Command> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut loaded: Option<Loaded> = None;
        for c in rx {
            let b = match c {
                Command::Unload => {
                    loaded = None;
                    continue;
                }
                Command::Translate(b) => b,
            };
            let r = (|| {
                let pack = manifest().pack_for(&b.source, &b.target).with_context(|| format!("cannot translate from {}", b.source))?;
                if loaded.as_ref().is_none_or(|l| l.pack != pack.id) {
                    loaded = None;
                    let dir = store.pack(pack, &mut |done, total| {
                        emit(Event::Download { done, total });
                        current.load(Ordering::Relaxed) == b.turn
                    })?;
                    loaded = Some(Loaded::new(pack, &dir)?);
                }
                let texts: Vec<&str> = b.items.iter().map(|i| i.1.as_str()).collect();
                loaded.as_ref().context("no model")?.translate(pack, &b.target, &texts)
            })();
            emit(match r {
                Ok(t) => Event::Done { turn: b.turn, items: b.items.iter().map(|i| i.0).zip(t).collect() },
                Err(e) => Event::Failed { turn: b.turn, error: format!("{e:#}") },
            });
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::tidy;

    #[test]
    fn removes_only_unclosed_quotes() {
        assert_eq!(tidy(" “Você tem"), "Você tem");
        assert_eq!(tidy("“Você” tem"), "“Você” tem");
        assert_eq!(tidy("\"a\""), "\"a\"");
    }
}
