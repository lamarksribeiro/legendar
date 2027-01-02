//! What is remembered between runs.
use crate::os::{self, Place};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Which recognizer writes down what is said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accuracy {
    /// The larger one for songs, the small ones for everything else.
    #[default]
    Auto,
    High,
    Fast,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Subtitle language, or "off".
    pub subtitles: Option<String>,
    pub volume: f64,
    /// Version 1.1.0 had another one, `precise`, which could also mean that the computer had been busy once.
    pub accuracy: Accuracy,
}

impl Default for Config {
    fn default() -> Self {
        Self { subtitles: None, volume: 100.0, accuracy: Accuracy::Auto }
    }
}

pub fn dir() -> Option<PathBuf> {
    base("XDG_CONFIG_HOME", Place::Config)
}

/// Where each video stopped.
pub fn state_dir() -> Option<PathBuf> {
    base("XDG_STATE_HOME", Place::State)
}

pub fn data_dir() -> Option<PathBuf> {
    base("XDG_DATA_HOME", Place::Data)
}

fn base(variable: &str, place: Place) -> Option<PathBuf> {
    let set = std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute());
    set.or_else(|| os::place(place)).map(|d| d.join("legendar"))
}

impl Config {
    pub fn load() -> Self {
        dir().and_then(|d| std::fs::read(d.join("config.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Losing a preference is not worth an error message.
    pub fn save(&self) {
        let Some(d) = dir() else { return };
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join("config.json"), s + "\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_starts_with_automatic() {
        let read = |s: &str| serde_json::from_str::<Config>(s).unwrap();
        assert_eq!(read(r#"{"subtitles":"pt-BR","volume":80.0,"precise":false}"#).accuracy, Accuracy::Auto);
        let fast = Config { accuracy: Accuracy::Fast, ..Default::default() };
        let saved = serde_json::to_string(&fast).unwrap();
        assert!(saved.contains(r#""accuracy":"fast""#) && read(&saved) == fast, "{saved}");
    }
}
