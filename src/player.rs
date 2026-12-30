//! mpv, dressed in our interface and driven over its IPC socket.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const UI: &str = include_str!("../assets/ui/legendar.lua");
const KEYS: &str = include_str!("../assets/ui/input.conf");
const CONF: &str = include_str!("../assets/ui/mpv.conf");

pub enum Event {
    Loaded,
    Unloaded,
    Changed(String, Value),
    /// What the interface asks for: `script-message legendar <args...>`.
    Asked(Vec<String>),
    Closed,
}

type Waiting = Arc<Mutex<HashMap<u64, Sender<Value>>>>;

pub struct Player {
    child: Child,
    socket: UnixStream,
    waiting: Waiting,
    next: AtomicU64,
}

impl Player {
    /// `dir` is a private directory for the socket and the interface files.
    pub fn open(
        dir: &Path,
        files: &[String],
        volume: f64,
        ui: &str,
        extra: &[String],
        emit: impl Fn(Event) + Send + 'static,
    ) -> Result<Self> {
        for (name, body) in [("legendar.lua", UI), ("input.conf", KEYS), ("mpv.conf", CONF)] {
            std::fs::write(dir.join(name), body)?;
        }
        let at = |f: &str| dir.join(f).display().to_string();
        let mut cmd = Command::new("mpv");
        cmd.args(["--no-config", "--load-scripts=no", "--osc=no"])
            .arg(format!("--include={}", at("mpv.conf")))
            .arg(format!("--input-conf={}", at("input.conf")))
            .arg(format!("--script={}", at("legendar.lua")))
            .arg(format!("--script-opts=legendar-ui={ui}"))
            .arg(format!("--input-ipc-server={}", at("mpv.sock")))
            .arg(format!("--volume={volume}"));
        // With --no-config mpv has nowhere to keep these.
        if let Some(d) = crate::config::state_dir() {
            cmd.arg(format!("--watch-later-dir={}", d.join("positions").display()));
        }
        if let Some(d) = crate::config::user_dir("PICTURES") {
            cmd.arg(format!("--screenshot-directory={}", d.display()));
        }
        // NVIDIA's driver keeps the colour object of the empty window; when mpv asks for its own as the first video
        // opens, compositors such as Hyprland close us (mpv issue 18868). The price is HDR shown as SDR.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() && Path::new("/proc/driver/nvidia/version").exists() {
            cmd.arg("--target-colorspace-hint=no");
        }
        // Anything mpv can do, for whoever wants it.
        if let Some(own) = crate::config::dir().map(|d| d.join("mpv.conf")).filter(|p| p.exists()) {
            cmd.arg(format!("--include={}", own.display()));
        }
        let mut child = cmd
            .args(extra)
            .arg("--")
            .args(files)
            .stdin(Stdio::null())
            .spawn()
            .context("mpv not found; install it with your package manager")?;
        let socket = loop {
            if let Ok(s) = UnixStream::connect(dir.join("mpv.sock")) {
                break s;
            }
            if let Some(status) = child.try_wait()? {
                bail!("mpv closed: {status}");
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        let waiting: Waiting = Default::default();
        let (reader, replies) = (BufReader::new(socket.try_clone()?), waiting.clone());
        std::thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                let Ok(mut v) = serde_json::from_str::<Value>(&line) else { continue };
                match v["event"].as_str() {
                    Some("file-loaded") => emit(Event::Loaded),
                    Some("end-file") => emit(Event::Unloaded),
                    Some("property-change") => emit(Event::Changed(v["name"].as_str().unwrap_or_default().into(), v["data"].take())),
                    Some("client-message") => {
                        let args: Vec<String> = serde_json::from_value(v["args"].take()).unwrap_or_default();
                        if args.first().is_some_and(|a| a == "legendar") {
                            emit(Event::Asked(args[1..].to_vec()));
                        }
                    }
                    Some(_) => {}
                    None => {
                        let w = v["request_id"].as_u64().and_then(|id| replies.lock().unwrap().remove(&id));
                        if let Some(w) = w {
                            let _ = w.send(v["data"].take());
                        }
                    }
                }
            }
            emit(Event::Closed);
        });
        let p = Self { child, socket, waiting, next: AtomicU64::new(1) };
        for (i, name) in ["time-pos", "pause", "volume", "aid"].iter().enumerate() {
            p.send(json!(["observe_property", i + 1, name]));
        }
        Ok(p)
    }

    /// `command` as in mpv's JSON IPC. Errors do not matter here: a closed window ends the program anyway.
    pub fn send(&self, command: Value) {
        self.write(json!({ "command": command }));
    }

    fn write(&self, v: Value) {
        let _ = (&self.socket).write_all(format!("{v}\n").as_bytes());
    }

    pub fn get(&self, property: &str) -> Value {
        self.ask(json!(["get_property", property]))
    }

    pub fn ask(&self, command: Value) -> Value {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        self.waiting.lock().unwrap().insert(id, tx);
        self.write(json!({ "command": command, "request_id": id }));
        rx.recv_timeout(Duration::from_secs(2)).unwrap_or(Value::Null)
    }

    pub fn set(&self, property: &str, v: Value) {
        self.send(json!(["set_property", property, v]));
    }

    pub fn wait(mut self) {
        let _ = self.child.wait();
    }
}
