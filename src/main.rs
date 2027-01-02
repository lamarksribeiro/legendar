//! Legendar: a video player that writes and translates subtitles in real time, on this machine.
mod app;
mod config;
mod langs;
mod language;
mod listen;
mod media;
mod models;
mod os;
mod player;
mod precise;
mod song;
mod subtitles;
mod translate;
mod voice;
mod whisper;

use anyhow::{bail, Context, Result};
use config::Accuracy;
use std::path::PathBuf;

const HELP: &str = "\
Legendar plays videos with subtitles written and translated on the fly, on your machine.

Usage: legendar [options] [file or URL]... [-- mpv options]

Options:
  -t, --to <lang>       subtitle language, or \"off\" (default: the last one used, else the system's)
  -f, --from <lang>     spoken language (default: detected)
  -e, --export <file>   write the subtitles to an .srt file instead of opening the player
      --precise         write with the larger model (814 MB, for computers with 8 threads and 8 GB)
      --fast            write with the small models (default: the larger one for songs, the small ones for the rest)
      --languages       list the languages
  -h, --help            show this help
  -V, --version         show the version

Examples:
  legendar movie.mkv
  legendar --to pt-BR https://example.com/video.m3u8
  legendar --to es --export movie.es.srt movie.mkv";

fn main() {
    os::prepare();
    match run() {
        Ok(()) => os::leave(true),
        Err(e) => {
            if !os::alert(&format!("{e:#}")) {
                eprintln!("legendar: {e:#}");
            }
            os::leave(false)
        }
    }
}

fn run() -> Result<()> {
    let mut o = app::Options { files: vec![], target: None, source: None, accuracy: None, mpv: vec![] };
    let mut export = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "-t" | "--to" => o.target = Some(target(&value()?)?),
            "-f" | "--from" => o.source = source(&value()?)?,
            "--precise" => o.accuracy = Some(Accuracy::High),
            "--fast" => o.accuracy = Some(Accuracy::Fast),
            "-e" | "--export" => export = Some(PathBuf::from(value()?)),
            "--languages" => return list(),
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("legendar {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--" => o.mpv = args.by_ref().collect(),
            s if s.starts_with('-') && s.len() > 1 => bail!("unknown option {s}; see --help"),
            _ => o.files.push(a),
        }
    }
    match export {
        None => app::play(o),
        Some(_) if o.files.len() != 1 => bail!("--export takes one file"),
        Some(to) => {
            let n = app::export(o, &to)?;
            println!("{n} subtitles written to {}", to.display());
            Ok(())
        }
    }
}

fn target(s: &str) -> Result<String> {
    if s == "off" {
        return Ok(s.into());
    }
    langs::target(s).map(String::from).with_context(|| format!("no subtitles in “{s}”; see --languages"))
}

fn source(s: &str) -> Result<Option<String>> {
    if s == "auto" {
        return Ok(None);
    }
    let code = langs::base(s).to_lowercase();
    match models::manifest().speech_for(&code) {
        Some(_) => Ok(Some(code)),
        None => bail!("cannot hear “{s}”; see --languages"),
    }
}

fn list() -> Result<()> {
    println!("Subtitles:");
    for (code, name) in langs::TARGETS {
        println!("  {code:<6} {name}");
    }
    println!("\nSpoken:");
    for code in models::manifest().spoken() {
        println!(
            "  {code:<6} {}{}",
            langs::name(code),
            if langs::can_translate(code) { "" } else { "  (subtitles in the same language only)" }
        );
    }
    Ok(())
}
