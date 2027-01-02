//! What is remembered between runs.
use crate::os::{self, Place};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Subtitle language, or "off".
    pub subtitles: Option<String>,
    pub volume: f64,
    /// The larger recognizer; `None`: if the computer is up to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precise: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self { subtitles: None, volume: 100.0, precise: None }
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
