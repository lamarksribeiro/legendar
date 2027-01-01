//! Which models exist, where they live on disk, and how they get there.
//!
//! `models.json` pins every file to a Hugging Face revision and its SHA-256, so a download is either exactly the file
//! this version was tested with or an error.
use crate::langs;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Deserialize)]
pub struct Remote {
    url: String,
    pub size: u64,
    sha256: String,
}

#[derive(Deserialize)]
pub struct Speech {
    pub id: String,
    pub languages: Vec<String>,
    file: Remote,
}

#[derive(Deserialize)]
pub struct Pack {
    pub id: String,
    /// `None` for the universal pack.
    pub source: Option<String>,
    pub target: Option<String>,
    /// Token that selects the variant to write (`>>pob<<`: Brazilian Portuguese).
    pub tag: Option<String>,
    files: BTreeMap<String, Remote>,
}

#[derive(Deserialize)]
pub struct Manifest {
    vad: Remote,
    language_id: Remote,
    /// Files of the one that is asked when the other is not sure.
    language_id_large: BTreeMap<String, Remote>,
    pub speech: Vec<Speech>,
    pub translation: Vec<Pack>,
}

pub fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("../models.json")).expect("models.json is checked by the tests"))
}

impl Manifest {
    pub fn speech_for(&self, lang: &str) -> Option<&Speech> {
        // The smallest bundle wins: one made for `bn` alone beats one that shares its size with five other languages.
        self.speech.iter().filter(|s| s.languages.iter().any(|l| l == lang)).min_by_key(|s| s.languages.len())
    }

    pub fn spoken(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.speech.iter().flat_map(|s| &s.languages).map(String::as_str).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The pack that translates `source` into `target`: a dedicated one when there is one, else the universal.
    pub fn pack_for(&self, source: &str, target: &str) -> Option<&Pack> {
        let (s, t) = (Some(source), Some(langs::base(target)));
        self.translation
            .iter()
            .find(|p| p.source.as_deref() == s && p.target.as_deref() == t)
            .or_else(|| self.translation.iter().find(|p| p.source.is_none() && langs::can_translate(source)))
    }
}

/// Reports (bytes so far, total bytes); returns false to give up.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open() -> Result<Self> {
        let data = crate::config::data_dir().context("no home directory")?;
        Ok(Self { dir: data.join("models") })
    }

    // The hash in the name makes a new model version a new file instead of a stale one.
    fn path(&self, kind: &str, id: &str, r: &Remote) -> PathBuf {
        self.dir.join(kind).join(format!("{id}-{}", &r.sha256[..8]))
    }

    pub fn vad(&self, p: Progress) -> Result<PathBuf> {
        self.one("speech", "vad", &manifest().vad, p)
    }

    pub fn language_id(&self, p: Progress) -> Result<PathBuf> {
        self.one("speech", "language-id", &manifest().language_id, p)
    }

    pub fn language_id_large(&self, p: Progress) -> Result<PathBuf> {
        self.folder("speech", "language-id-large", &manifest().language_id_large, p)
    }

    pub fn speech(&self, s: &Speech, p: Progress) -> Result<PathBuf> {
        self.one("speech", &s.id, &s.file, p)
    }

    fn one(&self, kind: &str, id: &str, r: &Remote, p: Progress) -> Result<PathBuf> {
        let dest = self.path(kind, id, r);
        if !dest.exists() {
            fetch(r, &dest, &mut |n| p(n, r.size))?;
        }
        Ok(dest)
    }

    pub fn pack(&self, k: &Pack, p: Progress) -> Result<PathBuf> {
        self.folder("translation", &k.id, &k.files, p)
    }

    fn folder(&self, kind: &str, id: &str, files: &BTreeMap<String, Remote>, p: Progress) -> Result<PathBuf> {
        let dir = self.path(kind, id, &files["model.bin"]);
        let missing: Vec<_> = files.iter().filter(|(n, _)| !dir.join(n).exists()).collect();
        let total: u64 = missing.iter().map(|(_, r)| r.size).sum();
        let mut before = 0;
        for (name, r) in missing {
            fetch(r, &dir.join(name), &mut |n| p(before + n, total))?;
            before += r.size;
        }
        Ok(dir)
    }
}

struct Hashing<'a, R> {
    inner: R,
    hash: Sha256,
    read: u64,
    on: &'a mut dyn FnMut(u64) -> bool,
}

impl<R: Read> Read for Hashing<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hash.update(&buf[..n]);
        self.read += n as u64;
        if !(self.on)(self.read) {
            return Err(io::Error::other("cancelled"));
        }
        Ok(n)
    }
}

fn fetch(r: &Remote, dest: &Path, on: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    let dir = dest.parent().context("no parent directory")?;
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    // One name per process: two windows may be downloading the same model.
    let tmp = dest.with_extension(format!("part{}", std::process::id()));
    clean(dir);
    let mut last = None;
    for wait in RETRIES {
        std::thread::sleep(wait);
        match fetch_once(r, &tmp, on) {
            Ok(()) => return Ok(fs::rename(&tmp, dest)?),
            Err(e) => last = Some(e),
        }
        let _ = fs::remove_file(&tmp);
        if !on(0) {
            break;
        }
    }
    Err(last.unwrap()).with_context(|| format!("could not download {}", r.url))
}

/// Removes what downloads that were killed left behind.
fn clean(dir: &Path) {
    let old = |f: &fs::DirEntry| {
        let part = f.path().extension().is_some_and(|e| e.to_string_lossy().starts_with("part"));
        part && f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 3600))
    };
    for f in fs::read_dir(dir).into_iter().flatten().flatten().filter(old) {
        let _ = fs::remove_file(f.path());
    }
}

fn fetch_once(r: &Remote, tmp: &Path, on: &mut dyn FnMut(u64) -> bool) -> Result<()> {
    let body = agent().get(&r.url).call()?.into_body().into_reader();
    let mut src = Hashing { inner: body, hash: Sha256::new(), read: 0, on };
    let mut out = io::BufWriter::new(File::create(tmp)?);
    if r.url.ends_with(".gz") {
        io::copy(&mut flate2::read::GzDecoder::new(&mut src), &mut out)?;
        io::copy(&mut src, &mut io::sink())?; // the hash covers the whole download
    } else {
        io::copy(&mut src, &mut out)?;
    }
    out.flush()?;
    let got: String = src.hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != r.sha256 {
        bail!("checksum mismatch: expected {}, got {got}", r.sha256);
    }
    Ok(())
}

/// Pause before each attempt: names fail to resolve and servers hiccup, but rarely for long.
pub const RETRIES: [Duration; 4] = [Duration::ZERO, Duration::from_millis(300), Duration::from_secs(1), Duration::from_secs(3)];

pub fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let s = Duration::from_secs;
        ureq::Agent::config_builder()
            .timeout_connect(Some(s(15))) // every address of the server, and TLS
            .timeout_per_read(Some(s(20)))
            .max_idle_connections(16)
            .max_idle_connections_per_host(8)
            .user_agent(concat!("legendar/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_pinned() {
        let m = manifest();
        let packs = m.translation.iter().flat_map(|p| p.files.values());
        for r in m.speech.iter().map(|s| &s.file).chain(packs).chain(m.language_id_large.values()).chain([&m.vad, &m.language_id]) {
            assert_eq!(r.sha256.len(), 64, "{}", r.url);
            assert!(r.url.starts_with("https://") && !r.url.contains("/resolve/main/"), "{}", r.url);
        }
    }

    #[test]
    fn chooses_packs() {
        let m = manifest();
        let id = |s, t| m.pack_for(s, t).map(|p| p.id.as_str());
        assert_eq!(id("en", "pt-BR"), Some("opus-en-pt"));
        assert_eq!(id("ja", "pt-BR"), Some("small100"));
        assert_eq!(id("en", "ja"), Some("small100"));
        assert_eq!(id("te", "en"), None);
    }

    #[test]
    fn chooses_speech_bundles() {
        let m = manifest();
        assert_eq!(m.speech_for("en").unwrap().id, "en-ru-uk");
        assert_eq!(m.speech_for("bn").unwrap().id, "bn");
        assert!(m.speech_for("xx").is_none());
        // Everything we can hear has a name to show.
        for l in m.spoken() {
            assert_ne!(langs::name(l), l, "no name for {l}");
        }
    }
}
