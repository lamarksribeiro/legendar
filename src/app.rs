//! Ties it together: the player says what is on screen, `listen` hears it ahead of time, `translate` turns it into the
//! chosen language, and the subtitle file is refreshed when nobody would notice.
use crate::config::{Accuracy, Config};
use crate::langs;
use crate::listen::{self, Job, Sentence};
use crate::media::{self, Input};
use crate::models::{manifest, Store};
use crate::os;
use crate::player::{self, Player};
use crate::precise;
use crate::subtitles::{self, Cue};
use crate::translate::{self, Batch, Command};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Sentences per translation request: enough to be fast, few enough to react to a jump.
const BATCH: usize = 12;
/// Subtitles ready ahead (seconds) before playing, and how long the viewer waits for them at most.
const MARGIN: f64 = 6.0;
const PATIENCE: Duration = Duration::from_secs(15);

/// How far ahead (seconds) the larger model may be needed before it is better to go there at once; how much earlier it
/// then begins; and the time a viewer who is looking for a place has to settle on it.
const LEAP: f64 = 45.0;
const LEAD: f64 = 3.0;
const SETTLE: Duration = Duration::from_millis(700);

pub enum Msg {
    Player(player::Event),
    Heard(u64, listen::Event),
    Translated(translate::Event),
    Picked(Vec<PathBuf>),
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    /// The file's own subtitles are on.
    Embedded,
    Off,
    Download,
    Detect,
    Work,
    Done,
    Silent,
    Error,
}

impl Phase {
    fn id(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Embedded => "embedded",
            Phase::Off => "off",
            Phase::Download => "download",
            Phase::Detect => "detect",
            Phase::Work => "work",
            Phase::Done => "done",
            Phase::Silent => "silent",
            Phase::Error => "error",
        }
    }
}

pub struct App {
    tx: Sender<Msg>,
    store: Arc<Store>,
    translator: Sender<Command>,
    player: Option<Player>,
    config: Config,
    srt: PathBuf,

    /// Subtitle language; `None`: off.
    target: Option<String>,
    /// Spoken language chosen by hand.
    chosen: Option<String>,
    accuracy: Accuracy,
    /// With the larger recognizer; `None`: not known yet, it depends on what is heard.
    precise: Option<bool>,
    /// This computer did not keep up with it.
    slow: bool,

    input: Option<Input>,
    phase: Phase,
    error: String,
    download: f64,
    /// Megabytes of what is being downloaded.
    size: u64,
    job: u64,
    cancel: Arc<AtomicBool>,
    working: bool,
    source: Option<String>,
    sentences: Vec<Sentence>,
    cues: Vec<Option<Vec<Cue>>>,
    /// The part the listener is at: where it began, and up to where it has heard.
    from: f64,
    heard: f64,
    /// The parts that were heard before, from one moment to another.
    covered: Vec<(f64, f64)>,
    /// When the listener last went somewhere else.
    moved: Instant,
    finished: bool,

    /// Changes whenever answers on their way stop being useful.
    turn: Arc<AtomicU64>,
    busy: bool,
    gave_up: bool,
    unloaded: bool,

    track: Option<i64>,
    /// Cues not in the subtitle file yet.
    fresh: Vec<(f64, f64)>,
    written: Instant,

    pos: f64,
    paused: bool,
    /// Paused by us since then, waiting for subtitles.
    hold: Option<Instant>,
    /// The viewer does not want to wait.
    released: bool,

    shown: String,
    shown_at: Instant,
}

/// A private directory that goes away with the program.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self> {
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        // What runs that were killed left behind
        for f in std::fs::read_dir(&base).into_iter().flatten().flatten() {
            let pid = f.file_name().to_str().and_then(|n| n.strip_prefix("legendar-")?.parse::<u32>().ok());
            if pid.is_some_and(|p| !os::alive(p)) {
                let _ = std::fs::remove_dir_all(f.path());
            }
        }
        let dir = base.join(format!("legendar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        os::private_dir(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Options {
    pub files: Vec<String>,
    pub target: Option<String>,
    pub source: Option<String>,
    pub accuracy: Option<Accuracy>,
    pub mpv: Vec<String>,
}

fn new(o: &Options, dir: &Path) -> Result<(App, Receiver<Msg>)> {
    let (tx, rx) = channel();
    let store = Arc::new(Store::open()?);
    let t = tx.clone();
    let turn = Arc::new(AtomicU64::new(0));
    let translator = translate::start(store.clone(), turn.clone(), move |e| {
        let _ = t.send(Msg::Translated(e));
    });
    let config = Config::load();
    let wanted = o.target.clone().or(config.subtitles.clone()).unwrap_or_else(|| langs::target(&langs::locale()).unwrap_or("en").into());
    let accuracy = o.accuracy.unwrap_or(config.accuracy);
    let app = App {
        tx,
        store,
        translator,
        player: None,
        config,
        srt: dir.join("subtitles.srt"),
        target: langs::target(&wanted).map(String::from),
        chosen: o.source.clone(),
        accuracy,
        precise: None,
        slow: false,
        input: None,
        phase: Phase::Idle,
        error: String::new(),
        download: 0.0,
        size: 0,
        job: 0,
        cancel: Default::default(),
        working: false,
        source: None,
        sentences: vec![],
        cues: vec![],
        from: 0.0,
        heard: 0.0,
        covered: vec![],
        moved: Instant::now(),
        finished: false,
        turn,
        busy: false,
        gave_up: false,
        unloaded: true,
        track: None,
        fresh: vec![],
        written: Instant::now(),
        pos: 0.0,
        paused: false,
        hold: None,
        released: false,
        shown: String::new(),
        shown_at: Instant::now(),
    };
    Ok((app, rx))
}

/// From `t`, as far as these parts reach without a hole.
fn follow_through(mut t: f64, parts: impl Iterator<Item = (f64, f64)> + Clone) -> f64 {
    while let Some(p) = parts.clone().find(|p| p.0 <= t + 0.5 && p.1 > t) {
        t = p.1;
    }
    t
}

/// Opens the window and stays until it is closed.
pub fn play(o: Options) -> Result<()> {
    let dir = Scratch::new()?;
    let (mut app, rx) = new(&o, &dir.0)?;
    let tx = app.tx.clone();
    let ui = langs::base(&langs::locale()).to_string();
    app.player = Some(Player::open(&dir.0, &o.files, app.config.volume, &ui, &o.mpv, move |e| {
        let _ = tx.send(Msg::Player(e));
    })?);
    // The interface also asks, in case it loads after this.
    app.greet();
    // A small file may be open before we were there to be told.
    if app.player.as_ref().is_some_and(|p| p.get("current-tracks/audio").is_object()) {
        app.opened();
    }
    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Msg::Player(player::Event::Closed)) => break,
            Ok(m) => {
                app.handle(m);
                while let Ok(m) = rx.try_recv() {
                    if matches!(m, Msg::Player(player::Event::Closed)) {
                        app.close();
                        return Ok(());
                    }
                    app.handle(m);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        app.follow();
        app.advance();
        app.refresh_subtitles();
        app.pace();
        app.show();
    }
    app.close();
    Ok(())
}

/// Writes the subtitles of one file, without a window.
pub fn export(o: Options, to: &Path) -> Result<usize> {
    let dir = Scratch::new()?;
    let (mut app, rx) = new(&o, &dir.0)?;
    let file = o.files.first().context("nothing to export")?;
    if app.target.is_none() {
        app.target = Some("en".into());
    }
    app.input = Some(Input { url: file.clone(), ..Default::default() });
    app.start();
    loop {
        app.handle(rx.recv()?);
        while let Ok(m) = rx.try_recv() {
            app.handle(m);
        }
        app.advance();
        match app.phase {
            Phase::Error => bail!("{}", app.error),
            Phase::Silent => bail!("nobody speaks in this file"),
            Phase::Done => break,
            _ => {}
        }
    }
    let cues = app.all_cues();
    subtitles::write(to, &cues)?;
    Ok(cues.len())
}

impl App {
    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Player(e) => self.on_player(e),
            Msg::Heard(job, e) if job == self.job => self.on_heard(e),
            Msg::Heard(..) => {}
            Msg::Translated(e) => self.on_translated(e),
            Msg::Picked(files) => self.load(&files),
        }
    }

    fn close(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.config.save();
        if let Some(p) = self.player.take() {
            p.wait();
        }
    }

    // --- the player ---

    fn on_player(&mut self, e: player::Event) {
        match e {
            // Closing always comes in between: with something open, this is what we already found when we arrived.
            player::Event::Loaded if self.input.is_some() => {}
            player::Event::Loaded => self.opened(),
            player::Event::Unloaded => {
                self.reset();
                self.input = None;
                self.phase = Phase::Idle;
            }
            player::Event::Changed(name, v) => match name.as_str() {
                "time-pos" => self.pos = v.as_f64().unwrap_or(self.pos),
                "pause" => self.on_pause(),
                "volume" => self.config.volume = v.as_f64().unwrap_or(self.config.volume),
                "aid" => self.on_audio_track(),
                _ => {}
            },
            player::Event::Asked(args) => {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                self.on_asked(&a);
            }
            player::Event::Closed => {}
        }
    }

    /// The event may be older than our own last pause, so it only says that it is time to look.
    fn on_pause(&mut self) {
        let Some(paused) = self.player.as_ref().and_then(|p| p.get("pause").as_bool()) else { return };
        self.paused = paused;
        if !paused && self.hold.take().is_some() {
            self.released = true; // the viewer pressed play while we were waiting
        }
    }

    fn opened(&mut self) {
        self.reset();
        self.pos = 0.0;
        self.input = self.listening_to();
        let Some(p) = &self.player else { return };
        if self.input.is_none() {
            self.phase = Phase::Silent;
            return;
        }
        let Some(target) = self.target.clone() else {
            self.phase = Phase::Off;
            return;
        };
        // Subtitles made by people beat ours: use them when the file brings the right language.
        let tracks = p.get("track-list");
        let own = tracks.as_array().into_iter().flatten().find(|t| {
            let lang = t["lang"].as_str();
            t["type"] == "sub" && t["forced"] != true && lang.map_or(t["external"] == true, |l| langs::same(l, &target))
        });
        if let Some(id) = own.and_then(|t| t["id"].as_i64()) {
            p.set("sid", json!(id));
            self.phase = Phase::Embedded;
            return;
        }
        self.start();
    }

    fn listening_to(&self) -> Option<Input> {
        let p = self.player.as_ref()?;
        let track = p.get("current-tracks/audio");
        track.as_object()?;
        let stream = track["ff-index"].as_u64();
        let channels = track["demux-channel-count"].as_u64();
        let tag = track["lang"].as_str().map(String::from);
        let live = p.get("duration").as_f64().is_none_or(|d| d <= 0.0);
        if let Some(f) = track["external-filename"].as_str() {
            return Some(Input { url: f.into(), stream, channels, tag, live, ..Default::default() });
        }
        let path = p.get("path").as_str()?.to_string();
        let opened = p.get("stream-open-filename").as_str().unwrap_or(&path).to_string();
        // A page such as a YouTube video, whose address mpv had yt-dlp turn into one for the media.
        let told = p.get("user-data/mpv/ytdl/json-subprocess-result");
        let page = (!told.is_null() && opened != path && path.contains("://")).then(|| path.clone());
        let found = page.as_ref().and_then(|_| media::found(told["stdout"].as_str()?));
        // mpv may also rewrite a plain address into an internal playlist (`edl://`), of no use to anyone else.
        let url = if opened.starts_with("edl://") { path } else { opened };
        Some(Input { url, page, found, stream, channels, tag, live })
    }

    fn on_audio_track(&mut self) {
        if self.input.is_none() || !self.working {
            return;
        }
        let mut now = self.listening_to();
        // How long a live stream is may become known later; it is still the same one.
        if let (Some(a), Some(b)) = (&mut now, &self.input) {
            a.live = b.live;
        }
        if now.is_some() && now != self.input {
            self.reset();
            self.input = now;
            self.start();
        }
    }

    fn on_asked(&mut self, args: &[&str]) {
        match args {
            ["hello"] => self.greet(),
            ["target", "off"] => {
                self.target = None;
                self.config.subtitles = Some("off".into());
                self.set_track(json!("no"));
                self.hold_off();
                self.phase = if self.input.is_some() { Phase::Off } else { Phase::Idle };
            }
            ["target", code] => {
                let Some(code) = langs::target(code) else { return };
                self.config.subtitles = Some(code.into());
                let changed = self.target.as_deref() != Some(code);
                self.target = Some(code.into());
                if self.input.is_none() {
                    return;
                }
                if !self.working {
                    self.start();
                } else {
                    if changed || self.gave_up {
                        self.retranslate();
                    }
                    if let Some(t) = self.track {
                        self.set_track(json!(t));
                    }
                    self.settle();
                }
            }
            ["embedded", id] => {
                if let Ok(id) = id.parse::<i64>() {
                    self.set_track(json!(id));
                    self.hold_off();
                    self.phase = Phase::Embedded;
                }
            }
            ["source", code] => {
                self.chosen = (*code != "auto").then(|| code.to_string());
                if self.input.is_some() && self.target.is_some() {
                    self.reset();
                    self.start();
                }
            }
            ["accuracy", which] => {
                let Ok(accuracy) = serde_json::from_value(json!(which)) else { return };
                if accuracy == self.accuracy && !self.slow {
                    return;
                }
                (self.accuracy, self.config.accuracy, self.slow) = (accuracy, accuracy, false);
                let same = self.precise.is_some() && self.precise == self.recognizer();
                if self.input.is_some() && self.target.is_some() && self.working && !same {
                    self.reset();
                    self.start();
                }
            }
            ["open"] => {
                let tx = self.tx.clone();
                let window = self.player.as_ref().and_then(|p| p.get("window-id").as_i64());
                std::thread::spawn(move || {
                    let d = os::dialog(window).add_filter("Video, audio", EXTENSIONS).add_filter("*", &["*"]);
                    if let Some(files) = d.pick_files() {
                        let _ = tx.send(Msg::Picked(files));
                    }
                });
            }
            ["save"] => {
                let r = self.save();
                self.tell(
                    "saved",
                    match r {
                        Ok(p) => json!({ "path": p.display().to_string() }),
                        Err(e) => json!({ "error": format!("{e:#}") }),
                    },
                );
            }
            _ => {}
        }
    }

    fn greet(&mut self) {
        let of = |l: &[(&str, &str)]| l.iter().map(|(c, n)| json!({ "code": c, "name": n })).collect::<Vec<_>>();
        let mut spoken: Vec<(&str, &str)> = manifest().spoken().into_iter().map(|c| (c, langs::name(c))).collect();
        // The most spoken first, in the same order as the subtitle languages.
        spoken.sort_by_key(|(c, _)| langs::TARGETS.iter().position(|t| langs::base(t.0) == *c).unwrap_or(usize::MAX));
        self.tell("languages", json!({ "targets": of(langs::TARGETS), "spoken": of(&spoken) }));
        self.shown.clear();
    }

    fn load(&mut self, files: &[PathBuf]) {
        let Some(p) = &self.player else { return };
        for (i, f) in files.iter().enumerate() {
            p.send(json!(["loadfile", f, if i == 0 { "replace" } else { "append" }]));
        }
        p.set("pause", json!(false));
    }

    fn set_track(&self, id: Value) {
        if let Some(p) = &self.player {
            p.set("sid", id);
        }
    }

    // --- listening ---

    /// Forgets everything about the current audio.
    fn reset(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.job += 1;
        self.working = false;
        self.source = None;
        self.sentences.clear();
        self.covered.clear();
        (self.from, self.heard) = (0.0, 0.0);
        self.finished = false;
        self.released = false;
        self.error.clear();
        if let (Some(p), Some(t)) = (&self.player, self.track.take()) {
            p.send(json!(["sub-remove", t]));
        }
        self.retranslate();
        self.hold_off();
    }

    fn retranslate(&mut self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
        self.gave_up = false;
        self.cues = vec![None; self.sentences.len()];
        self.fresh.clear();
        if self.track.is_some() {
            let _ = subtitles::write(&self.srt, &[]);
            self.reload();
        }
    }

    /// Whether the larger recognizer is the one for this video; `None`: only the sound tells.
    fn recognizer(&self) -> Option<bool> {
        let input = self.input.as_ref()?;
        match self.accuracy {
            Accuracy::High => Some(true),
            Accuracy::Fast => Some(false),
            Accuracy::Auto if self.slow || input.live || !precise::suits() => Some(false),
            Accuracy::Auto => input.found.as_ref().is_some_and(|f| f.music).then_some(true),
        }
    }

    fn start(&mut self) {
        if self.input.is_none() {
            return;
        }
        self.precise = self.recognizer();
        self.working = true;
        self.phase = Phase::Detect;
        // The larger model takes a while to go through a film: it begins where the viewer is.
        self.pos = self.player.as_ref().and_then(|p| p.get("time-pos").as_f64()).unwrap_or(self.pos);
        self.listen(if self.precise == Some(true) && self.pos > LEAP { self.pos - LEAD } else { 0.0 }, f64::INFINITY);
        let _ = subtitles::write(&self.srt, &[]);
        if let Some(p) = &self.player {
            p.ask(json!(["sub-add", self.srt, "select", "Legendar"]));
            self.track = p.get("sid").as_i64();
            if !self.paused {
                self.hold_on();
            }
        }
    }

    /// Hears one part of the audio, and leaves whatever it was hearing.
    fn listen(&mut self, from: f64, to: f64) {
        let Some(input) = self.input.clone() else { return };
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Default::default();
        self.job += 1;
        (self.from, self.heard, self.moved) = (from, from, Instant::now());
        let job = Job {
            input,
            language: self.chosen.clone().or(self.source.clone()),
            precise: self.precise,
            patient: self.player.is_none(),
            from,
            to,
            cancel: self.cancel.clone(),
        };
        let (id, tx, store) = (self.job, self.tx.clone(), self.store.clone());
        std::thread::spawn(move || {
            listen::run(&store, job, &mut |e| {
                let _ = tx.send(Msg::Heard(id, e));
            })
        });
    }

    /// Goes where the viewer went, if nothing was heard there and the listener is not about to arrive.
    fn follow(&mut self) {
        if !self.working || self.finished || !self.shows_ours() || self.source.is_none() || self.moved.elapsed() < SETTLE {
            return;
        }
        let next = self.heard_from(self.pos);
        let coming = next >= self.from && (self.precise != Some(true) || next - self.heard <= LEAP);
        if next.is_finite() && !coming {
            self.keep();
            // A little before, for the beginning of what is being said, but not over what was already heard.
            let before = self.covered.iter().map(|c| c.1).filter(|b| *b <= next).fold(0.0, f64::max);
            self.listen((next - LEAD).max(before), self.covered_from(next));
        }
    }

    /// Remembers what was heard, before the listener goes somewhere else.
    fn keep(&mut self) {
        if self.heard > self.from {
            self.covered.push((self.from, self.heard));
        }
    }

    /// The listener got to the end of its part. Sends it to one that is missing, or says that there is none.
    fn whole(&mut self) -> bool {
        self.heard = self.covered_from(self.from);
        self.keep();
        let ahead = self.heard_from(self.pos);
        let next = if ahead.is_finite() { ahead } else { self.heard_from(0.0) };
        if next.is_finite() {
            self.listen(next, self.covered_from(next));
        }
        next.is_infinite()
    }

    /// The first moment from `t` on that was not heard.
    fn heard_from(&self, t: f64) -> f64 {
        follow_through(t, self.covered.iter().copied().chain([(self.from, self.heard)]))
    }

    /// Where the next part that was heard begins.
    fn covered_from(&self, t: f64) -> f64 {
        self.covered.iter().map(|c| c.0).filter(|a| *a > t).fold(f64::INFINITY, f64::min)
    }

    fn on_heard(&mut self, e: listen::Event) {
        use listen::Event::*;
        match e {
            Download { done, total } => self.downloading(done, total),
            Listening => self.settle(),
            Language(l) => {
                self.source = Some(l);
                self.settle();
            }
            Sentence(s) => {
                // Two parts may share the sentence between them.
                if !self.covered.iter().any(|c| c.0 <= s.start && s.start < c.1) {
                    self.sentences.push(s);
                    self.cues.push(None);
                }
            }
            Until(t) => self.heard = t,
            Precise(p) => {
                // What the small one wrote in the meantime makes way for what the larger one will.
                if p && self.precise.is_none() {
                    self.sentences.clear();
                    self.heard = self.from;
                    self.retranslate();
                }
                self.precise = Some(p);
            }
            Slow => (self.precise, self.slow) = (Some(false), true),
            Finished | NoSpeech => {
                if self.whole() {
                    self.finished = true;
                    if self.sentences.is_empty() {
                        self.phase = Phase::Silent;
                        self.hold_off();
                    } else {
                        self.settle();
                    }
                }
            }
            Failed(e) => self.fail(e),
        }
    }

    fn fail(&mut self, e: String) {
        self.error = e;
        self.phase = Phase::Error;
        self.finished = true;
        self.hold_off();
    }

    fn downloading(&mut self, done: u64, total: u64) {
        if self.shows_ours() {
            self.phase = Phase::Download;
            self.download = done as f64 / total.max(1) as f64;
            self.size = total / 1_000_000;
            if done >= total {
                self.settle();
            }
        }
    }

    fn shows_ours(&self) -> bool {
        self.target.is_some() && !matches!(self.phase, Phase::Idle | Phase::Embedded | Phase::Off | Phase::Error | Phase::Silent)
    }

    /// The phase that follows from what is known.
    fn settle(&mut self) {
        if matches!(self.phase, Phase::Error | Phase::Silent) && !self.error.is_empty() || !self.working {
            return;
        }
        self.phase = if self.source.is_none() {
            Phase::Detect
        } else if self.finished && self.cues.iter().all(Option::is_some) {
            Phase::Done
        } else {
            Phase::Work
        };
    }

    // --- translating ---

    fn turn(&self) -> u64 {
        self.turn.load(Ordering::Relaxed)
    }

    /// The words themselves are shown when they are already in the wanted language, or when nothing translates them.
    fn as_spoken(&self) -> bool {
        match (&self.source, &self.target) {
            (Some(s), Some(t)) => langs::base(t) == s || manifest().pack_for(s, t).is_none(),
            _ => false,
        }
    }

    fn advance(&mut self) {
        if self.target.is_none() || self.gave_up || !self.shows_ours() {
            return;
        }
        let Some(source) = self.source.clone() else { return };
        let missing = |a: &Self| (0..a.cues.len()).filter(|&i| a.cues[i].is_none()).collect::<Vec<_>>();
        if self.as_spoken() {
            for i in missing(self) {
                let text = self.sentences[i].text.clone();
                self.place(i, &text);
            }
        } else if !self.busy {
            // What is on screen first, then what comes next, and what was already seen last.
            let mut todo = missing(self);
            todo.sort_by_key(|&i| (self.sentences[i].end < self.pos, i));
            todo.truncate(BATCH);
            if !todo.is_empty() {
                self.busy = true;
                self.unloaded = false;
                let items = todo.into_iter().map(|i| (i, self.sentences[i].text.clone())).collect();
                let target = self.target.clone().unwrap_or_default();
                let _ = self.translator.send(Command::Translate(Batch { turn: self.turn(), source, target, items }));
            }
        }
        if self.finished && self.phase == Phase::Work {
            self.settle();
        }
        if self.phase == Phase::Done && !self.unloaded {
            self.unloaded = true;
            let _ = self.translator.send(Command::Unload);
        }
    }

    fn on_translated(&mut self, e: translate::Event) {
        match e {
            translate::Event::Download { done, total } => self.downloading(done, total),
            translate::Event::Done { turn, items } => {
                self.busy = false;
                if turn == self.turn() {
                    for (i, text) in items {
                        self.place(i, &text);
                    }
                    if self.shows_ours() {
                        self.settle();
                    }
                }
            }
            translate::Event::Failed { turn, error } => {
                self.busy = false;
                if turn == self.turn() {
                    self.gave_up = true;
                    self.fail(error);
                }
            }
        }
    }

    fn place(&mut self, i: usize, text: &str) {
        let cues = subtitles::lay_out(&self.sentences[i], text);
        self.fresh.extend(cues.iter().map(|c| (c.start, c.end)));
        self.cues[i] = Some(cues);
    }

    fn all_cues(&self) -> Vec<Cue> {
        let mut all: Vec<Cue> = self.cues.iter().flatten().flatten().cloned().collect();
        // The parts are not always heard in order.
        all.sort_by(|a, b| a.start.total_cmp(&b.start));
        all
    }

    // --- showing ---

    /// Up to where, from the current position, no subtitle is missing.
    fn ready(&self) -> f64 {
        let heard = if self.finished { f64::INFINITY } else { self.heard_from(self.pos) };
        let waiting = (0..self.cues.len()).filter(|&i| self.cues[i].is_none() && self.sentences[i].end > self.pos);
        waiting.map(|i| self.sentences[i].start).fold(heard, f64::min)
    }

    /// Reloading makes the current subtitle blink, so it waits for a silence unless something is due now.
    fn refresh_subtitles(&mut self) {
        if self.fresh.is_empty() || self.track.is_none() {
            return;
        }
        let pos = self.pos;
        let due = self.fresh.iter().any(|&(a, b)| a < pos + 1.5 && b > pos);
        let talking = self.cues.iter().flatten().flatten().any(|c| c.start <= pos && pos <= c.end);
        if due || self.hold.is_some() || (!talking && self.written.elapsed() > Duration::from_millis(400)) {
            if subtitles::write(&self.srt, &self.all_cues()).is_ok() {
                self.reload();
            }
            self.fresh.clear();
            self.written = Instant::now();
        }
    }

    fn reload(&self) {
        if let (Some(p), Some(t)) = (&self.player, self.track) {
            p.send(json!(["sub-reload", t]));
        }
    }

    fn hold_on(&mut self) {
        self.hold = Some(Instant::now());
        self.paused = true;
        if let Some(p) = &self.player {
            p.set("pause", json!(true));
        }
    }

    fn hold_off(&mut self) {
        if self.hold.take().is_some() {
            self.paused = false;
            if let Some(p) = &self.player {
                p.set("pause", json!(false));
            }
        }
    }

    /// Plays only what already has subtitles, within reason.
    fn pace(&mut self) {
        if !self.shows_ours() {
            return;
        }
        let ready = self.ready();
        if let Some(since) = &mut self.hold {
            if self.phase == Phase::Download {
                *since = Instant::now(); // a download shows its progress: waiting makes sense
            }
            let late = since.elapsed() > PATIENCE;
            if late || ready >= self.pos + MARGIN {
                self.released = late;
                self.hold_off();
            }
        } else if ready > self.pos {
            self.released = false;
        } else if !self.paused && !self.released {
            self.hold_on();
        }
    }

    fn tell(&self, what: &str, v: Value) {
        if let Some(p) = &self.player {
            p.send(json!(["script-message-to", "legendar", what, v.to_string()]));
        }
    }

    fn show(&mut self) {
        if self.shown_at.elapsed() < Duration::from_millis(100) {
            return;
        }
        self.shown_at = Instant::now();
        let ready = self.ready();
        let state = json!({
            "phase": self.phase.id(),
            "holding": self.hold.is_some(),
            "source": self.source,
            "source_name": self.source.as_deref().map(langs::name),
            "auto": self.chosen.is_none(),
            "target": self.target,
            "target_name": self.target.as_deref().map(langs::name),
            "as_spoken": self.as_spoken(),
            "download": (self.download * 100.0).round(),
            "size": self.size,
            "accuracy": self.accuracy,
            "precise": self.precise,
            "ready": if ready.is_finite() { json!(ready.round()) } else { json!(-1) },
            "track": self.track,
            "error": self.error,
        });
        let s = state.to_string();
        if s != self.shown {
            self.tell("state", state);
            self.shown = s;
        }
    }

    fn save(&self) -> Result<PathBuf> {
        let cues = self.all_cues();
        if cues.is_empty() {
            bail!("none"); // the interface has words for this one
        }
        let (input, target) = (self.input.as_ref().context("nothing open")?, self.target.as_deref().context("subtitles are off")?);
        let file = Path::new(&input.url);
        let (dir, stem) = if file.is_file() {
            (file.parent().unwrap_or(Path::new(".")).to_path_buf(), file.file_stem().unwrap_or_default().to_string_lossy().into_owned())
        } else {
            let title =
                self.player.as_ref().and_then(|p| p.get("media-title").as_str().map(String::from)).unwrap_or_else(|| "video".into());
            (os::place(os::Place::Downloads).context("no home directory")?, title)
        };
        let stem: String = stem.chars().map(|c| if os::forbidden(c) || c.is_control() { '-' } else { c }).take(120).collect();
        // Never over a file that is already there.
        let names = std::iter::once(format!("{stem}.{target}.srt")).chain((2..100).map(|n| format!("{stem}.{target}.{n}.srt")));
        let path = names.map(|n| dir.join(n)).find(|p| !p.exists()).context("too many copies")?;
        std::fs::write(&path, subtitles::srt(&cues)).with_context(|| format!("cannot write {}", path.display()))?;
        Ok(path)
    }
}

const EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "ts", "m2ts", "mpg", "mpeg", "wmv", "flv", "ogv", "3gp", "m3u8", "m3u", "mp3", "m4a", "aac",
    "flac", "ogg", "opus", "wav",
];

#[cfg(test)]
mod tests {
    use super::follow_through;

    #[test]
    fn parts_join_when_they_touch() {
        let parts = [(600.0, 900.0), (0.0, 120.0), (120.3, 300.0)];
        let to = |t| follow_through(t, parts.iter().copied());
        assert_eq!((to(0.0), to(50.0), to(300.0), to(400.0), to(600.0)), (300.0, 300.0, 300.0, 400.0, 900.0));
        assert!(follow_through(10.0, [(0.0, f64::INFINITY)].into_iter()).is_infinite());
    }
}
