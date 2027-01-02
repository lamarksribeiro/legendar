//! The real program on a real voice. Needs ffmpeg, mpv and the network (about 1.2 GB of models the first time):
//! `cargo test --release -- --ignored`
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[path = "../src/os/mod.rs"]
#[allow(dead_code)]
mod os;

const VOICE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fr.mkv");

const FAST: &[&str] = &["--fast"];
const PRECISE: &[&str] = &["--precise"];

/// Preferences go to a temporary place; models stay where they are, to be downloaded once.
fn legendar(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_legendar"));
    c.env("XDG_CONFIG_HOME", home).env("XDG_STATE_HOME", home).env("XDG_RUNTIME_DIR", home).env("LC_ALL", "C.UTF-8");
    c
}

fn home(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("legendar-test-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn export(home: &Path, to: &str, how: &[&str]) -> String {
    let srt = home.join(format!("{to}.srt"));
    let out = legendar(home).args(how).args(["--to", to, "--export"]).arg(&srt).arg(VOICE).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    std::fs::read_to_string(srt).unwrap().to_lowercase()
}

#[test]
#[ignore = "downloads models"]
fn hears_french_and_translates_it() {
    let home = home("export");
    let fr = export(&home, "fr", FAST);
    assert!(fr.starts_with("1\n00:00:0"), "{fr}");
    assert!(fr.contains("accident") && fr.contains("athlètes"), "{fr}");
    let pt = export(&home, "pt-BR", FAST);
    assert!(pt.contains("acidente") && pt.contains("atletas"), "{pt}");
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
#[ignore = "downloads models"]
fn speech_is_for_the_small_models() {
    let home = home("automatic");
    assert_eq!(export(&home, "fr", &[]), export(&home, "fr", FAST));
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
#[ignore = "downloads models"]
fn hears_french_with_the_larger_model() {
    let home = home("precise");
    let fr = export(&home, "fr", PRECISE);
    assert!(fr.contains("accident") && fr.contains("athlètes"), "{fr}");
    // It writes the text that is there once, in order.
    let starts: Vec<&str> = fr.lines().filter_map(|l| l.split_once(" --> ")).map(|t| t.0).collect();
    assert!(starts.windows(2).all(|w| w[0] < w[1]), "{fr}");
    assert_eq!(fr.matches("athlètes").count(), export(&home, "fr", FAST).matches("athlètes").count(), "{fr}");
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
#[ignore = "downloads models"]
fn closes_in_the_middle_of_its_work() {
    let home = home("close");
    export(&home, "fr", PRECISE); // the model is here, so what follows is not a download
    for wait in [500, 1500, 3000] {
        let mut child =
            legendar(&home).args(["--precise", "--from", "fr", "--to", "fr", VOICE, "--", "--vo=null", "--ao=null"]).spawn().unwrap();
        let socket = os::endpoint(&home.join(format!("legendar-{}", child.id())));
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut to = loop {
            match os::connect(&socket) {
                Ok(s) => break s,
                Err(e) => assert!(Instant::now() < deadline && child.try_wait().unwrap().is_none(), "no player: {e}"),
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        std::thread::sleep(Duration::from_millis(wait));
        writeln!(to, "{}", json!({ "command": ["quit"] })).unwrap();
        let status = child.wait().unwrap();
        assert!(status.success(), "after {wait} ms: {status}");
    }
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
#[ignore = "downloads models"]
fn plays_with_subtitles() {
    let home = home("play");
    let mut child = legendar(&home).args(["--fast", "--to", "fr", VOICE, "--", "--vo=null", "--ao=null"]).spawn().unwrap();
    let socket = os::endpoint(&home.join(format!("legendar-{}", child.id())));
    let deadline = Instant::now() + Duration::from_secs(90);
    let stream = loop {
        match os::connect(&socket) {
            Ok(s) => break s,
            Err(e) => assert!(Instant::now() < deadline && child.try_wait().unwrap().is_none(), "no player: {e}"),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let (mut to, mut from) = (stream.try_clone().unwrap(), BufReader::new(stream));
    let mut ask = |command: Value| -> Value {
        writeln!(to, "{}", json!({ "command": command, "request_id": 7 })).unwrap();
        loop {
            let mut line = String::new();
            assert!(from.read_line(&mut line).unwrap() > 0, "the player closed");
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["request_id"] == 7 {
                return v["data"].clone();
            }
        }
    };
    let shown = loop {
        let text = ask(json!(["get_property", "sub-text"]));
        match text.as_str() {
            Some(t) if !t.is_empty() => break t.to_lowercase(),
            _ => assert!(Instant::now() < deadline, "no subtitle on screen"),
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(shown.contains("accident"), "{shown}");
    writeln!(to, "{}", json!({ "command": ["quit"] })).unwrap();
    assert!(child.wait().unwrap().success());
    assert!(!home.join(format!("legendar-{}", child.id())).exists(), "temporary files left behind");
    std::fs::remove_dir_all(home).unwrap();
}
