//! What is remembered between runs.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Subtitle language, or "off".
    pub subtitles: Option<String>,
    pub volume: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self { subtitles: None, volume: 100.0 }
    }
}

pub fn dir() -> Option<PathBuf> {
    base("XDG_CONFIG_HOME", ".config")
}

/// Where each video stopped.
pub fn state_dir() -> Option<PathBuf> {
    base("XDG_STATE_HOME", ".local/state")
}

fn base(variable: &str, default: &str) -> Option<PathBuf> {
    let set = std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute());
    set.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(default))).map(|d| d.join("legendar"))
}

/// A folder such as DOWNLOAD or PICTURES, in the user's language; the home directory when there is none.
pub fn user_dir(kind: &str) -> Option<PathBuf> {
    let asked = std::process::Command::new("xdg-user-dir").arg(kind).output().ok();
    let asked = asked.map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_dir());
    asked.or_else(|| std::env::var_os("HOME").map(PathBuf::from))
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
