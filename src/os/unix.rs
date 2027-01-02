use super::Place;
use std::ffi::OsStr;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub type Connection = UnixStream;

/// Where the player listens to us.
pub fn endpoint(dir: &Path) -> PathBuf {
    dir.join("mpv.sock")
}

pub fn connect(endpoint: &Path) -> std::io::Result<Connection> {
    UnixStream::connect(endpoint)
}

/// Between two steps, the threads of OpenMP spin while they wait, which makes everything several times slower when the
/// computer has anything else to do, such as showing a video. The library reads this before `main`, so we start again.
pub fn prepare() {
    const POLICY: &str = "OMP_WAIT_POLICY";
    if std::env::var_os(POLICY).is_none() {
        if let Ok(us) = std::env::current_exe() {
            // Comes back only if it fails, and then things just go slower.
            let _ = Command::new(us).args(std::env::args_os().skip(1)).env(POLICY, "passive").exec();
        }
    }
}

pub fn command(program: impl AsRef<OsStr>) -> Command {
    Command::new(program)
}

/// What only this system's mpv understands.
pub fn player_options() -> Vec<String> {
    let mut o = vec!["--wayland-app-id=legendar".to_string(), "--x11-name=legendar".into()];
    // NVIDIA's driver keeps the colour object of the empty window; when mpv asks for its own as the first video
    // opens, compositors such as Hyprland close us (mpv issue 18868). The price is HDR shown as SDR.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && Path::new("/proc/driver/nvidia/version").exists() {
        o.push("--target-colorspace-hint=no".into());
    }
    o
}

/// Ours only: whoever reaches the socket inside controls the player.
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(0o700).create(dir)
}

/// True when in doubt.
pub fn alive(pid: u32) -> bool {
    !Path::new("/proc/self").exists() || Path::new(&format!("/proc/{pid}")).exists()
}

pub fn place(p: Place) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let named = |kind: &str| {
        let o = Command::new("xdg-user-dir").arg(kind).output().ok()?;
        Some(PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_dir())
    };
    Some(match p {
        Place::Config => home.join(".config"),
        Place::State => home.join(".local/state"),
        Place::Data => home.join(".local/share"),
        Place::Downloads => named("DOWNLOAD").unwrap_or(home),
        Place::Pictures => named("PICTURES").unwrap_or(home),
    })
}

pub fn locale() -> String {
    String::new()
}

/// Characters a file name cannot have.
pub fn forbidden(c: char) -> bool {
    c == '/'
}

/// Shows an error to someone who did not start us from a terminal; false when there is no way to.
pub fn alert(_message: &str) -> bool {
    false
}

/// A file dialog that stays above the player.
pub fn dialog(_window: Option<i64>) -> rfd::FileDialog {
    rfd::FileDialog::new()
}

/// Bytes of memory in this computer.
pub fn memory() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kib = info.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.trim().trim_end_matches(" kB");
    Some(kib.trim().parse::<u64>().ok()? * 1024)
}
