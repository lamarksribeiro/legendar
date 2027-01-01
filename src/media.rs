//! Reads a video's audio faster than it plays: 16 kHz mono PCM out of any file or URL.
//!
//! For HLS it takes the lightest variant (the player keeps showing the best one) and fetches segments in parallel.
use crate::langs;
use crate::models::{agent, RETRIES};
use crate::os;
use anyhow::{bail, Context, Result};
use std::io::{Read, Write};
use std::process::{Child, ChildStdout, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ureq::ResponseExt;
use url::Url;

pub const RATE: usize = 16_000;
const PARALLEL: usize = 8;

/// What to listen to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub url: String,
    /// The page a site extractor (yt-dlp) has to resolve, instead of `url`.
    pub page: Option<String>,
    /// The page's audio, when the player's own extractor already found it: saves asking the site again.
    pub found: Option<String>,
    /// Index of the audio stream in the file; `None`: the first.
    pub stream: Option<u64>,
    pub channels: Option<u64>,
    /// Language tag of the chosen track, to find the same one among HLS renditions.
    pub tag: Option<String>,
}

/// PCM s16le. Dropping it stops ffmpeg.
pub struct Audio {
    child: Child,
    out: ChildStdout,
    started: bool,
}

impl Read for Audio {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.out.read(buf)?;
        // No sound at all because ffmpeg failed is not the same as nobody speaking.
        if n == 0 && !buf.is_empty() && !self.started && !self.child.wait()?.success() {
            return Err(std::io::Error::other("could not open the audio"));
        }
        self.started |= n > 0;
        Ok(n)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

enum Source {
    Direct(String),
    Segments(Vec<Url>),
}

pub fn open(i: &Input) -> Result<Audio> {
    let url = match &i.page {
        Some(p) => match &i.found {
            Some(u) if opens(u, PATIENCE) => u.clone(),
            _ => extract(p)?,
        },
        None => i.url.clone(),
    };
    let (feed, from, map, channels) = match resolve(&url, i.tag.as_deref())? {
        Source::Direct(u) => {
            // The stream index only means something in the very file the player opened.
            let map = i.stream.filter(|_| u == i.url).map_or("0:a:0".into(), |n| format!("0:{n}"));
            let n = i.channels.unwrap_or_else(|| channels(&u, None));
            (None, u, map, n)
        }
        Source::Segments(s) => {
            let rx = segments(s);
            let mut head = rx.recv().context("the playlist is empty")?.recv()??;
            // An fMP4 stream starts with a header that says nothing without the segment after it.
            if head.len() < 4096 {
                if let Ok(r) = rx.recv() {
                    head.extend(r.recv()??);
                }
            }
            let n = channels("pipe:0", Some(&head));
            (Some((head, rx)), "pipe:0".into(), "0:a:0".into(), n)
        }
    };
    // In surround sound the dialogue is in the centre channel; music and effects are mostly elsewhere.
    let mono = if channels == 6 || channels == 8 { "pan=mono|c0=FC" } else { "aformat=channel_layouts=mono" };
    let mut child = os::command("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i", &from, "-map", &map, "-vn", "-sn", "-dn", "-af"])
        // `async` fills gaps with silence, so a hole in the stream does not shift every later subtitle.
        .arg(format!("{mono},aresample={RATE}:async=1:first_pts=0"))
        .args(["-f", "s16le", "pipe:1"])
        .stdin(if feed.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("ffmpeg not found")?;
    if let Some((head, rx)) = feed {
        let mut to = child.stdin.take().context("ffmpeg stdin")?;
        thread::spawn(move || {
            if to.write_all(&head).is_err() {
                return;
            }
            // A segment that failed three times is skipped: a hole is better than no subtitles from there on.
            for r in rx {
                let Ok(r) = r.recv() else { return };
                if r.is_ok_and(|b| to.write_all(&b).is_err()) {
                    return;
                }
            }
        });
    }
    let out = child.stdout.take().context("ffmpeg stdout")?;
    Ok(Audio { child, out, started: false })
}

/// How long a site may refuse an address it has just given out. YouTube does it for up to 5 seconds.
const PATIENCE: Duration = Duration::from_secs(10);

/// False if the site still answers “forbidden” in the end. Any other trouble is left for ffmpeg to find.
fn opens(url: &str, patience: Duration) -> bool {
    let start = Instant::now();
    loop {
        match agent().get(url).header("Range", "bytes=0-0").call() {
            Err(ureq::Error::StatusCode(403)) if start.elapsed() < patience => thread::sleep(Duration::from_millis(400)),
            r => return !matches!(r, Err(ureq::Error::StatusCode(403))),
        }
    }
}

fn extract(page: &str) -> Result<String> {
    for _ in 0..2 {
        let url = ask_site(page)?;
        if opens(&url, PATIENCE) {
            return Ok(url);
        }
    }
    bail!("the site refused the audio")
}

/// The audio in what yt-dlp told the player (`--dump-single-json`), if it is a single video.
pub fn found(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let sound = |f: &&serde_json::Value| f["acodec"].as_str().is_some_and(|c| c != "none");
    let f = match v["requested_formats"].as_array() {
        Some(l) => l.iter().find(sound)?,
        None => Some(&v).filter(sound)?,
    };
    f["url"].as_str().filter(|u| u.starts_with("http")).map(String::from)
}

fn ask_site(page: &str) -> Result<String> {
    let o = os::command("yt-dlp")
        .args(["--no-playlist", "--no-warnings", "-f", "ba/b", "-g", "--", page])
        .stdin(Stdio::null())
        .output()
        .context("yt-dlp not found")?;
    let s = String::from_utf8_lossy(&o.stdout);
    s.lines().next().filter(|l| l.starts_with("http")).map(String::from).context("yt-dlp found no audio")
}

fn channels(from: &str, stdin: Option<&[u8]>) -> u64 {
    let p = os::command("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=channels", "-of", "csv=p=0", "-i", from])
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut p) = p else { return 2 };
    if let (Some(mut i), Some(b)) = (p.stdin.take(), stdin) {
        let _ = i.write_all(b); // ffprobe closes the pipe as soon as it knows
    }
    let out = p.wait_with_output().map(|o| o.stdout).unwrap_or_default();
    String::from_utf8_lossy(&out).lines().next().and_then(|l| l.trim_matches(',').parse().ok()).unwrap_or(2)
}

fn get(u: &str) -> Result<(Url, Vec<u8>)> {
    let u = Url::parse(u)?; // escapes what the client refuses, such as spaces and accents
    let mut last = String::new();
    for wait in RETRIES {
        thread::sleep(wait);
        match agent().get(u.as_str()).call() {
            Ok(r) => {
                let at = Url::parse(&r.get_uri().to_string())?;
                let mut v = Vec::new();
                match r.into_body().into_reader().read_to_end(&mut v) {
                    Ok(_) => return Ok((at, v)),
                    Err(e) => last = e.to_string(),
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    bail!("{last}")
}

fn resolve(url: &str, tag: Option<&str>) -> Result<Source> {
    let direct = || Ok(Source::Direct(url.into()));
    if !url.starts_with("http") || !url.contains(".m3u8") {
        return direct();
    }
    let Ok((mut at, body)) = get(url) else { return direct() };
    let mut text = String::from_utf8_lossy(&body).into_owned();
    if let Some(u) = lightest(&text, tag) {
        let (a, b) = get(at.join(&u)?.as_str())?;
        (at, text) = (a, String::from_utf8_lossy(&b).into_owned());
    }
    match segment_list(&text) {
        Some(l) => Ok(Source::Segments(l.iter().map(|s| at.join(s)).collect::<Result<_, _>>()?)),
        None => Ok(Source::Direct(at.into())),
    }
}

/// `KEY=value` or `KEY="value"` in an `#EXT-X-...:` line.
fn attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = line.split_once(':')?.1;
    while let Some((name, r)) = rest.split_once('=') {
        let (value, next) = match r.strip_prefix('"') {
            Some(q) => q.split_once('"').map(|(v, n)| (v, n.trim_start_matches(',')))?,
            None => r.split_once(',').unwrap_or((r, "")),
        };
        if name.trim() == key {
            return Some(value.trim());
        }
        rest = next;
    }
    None
}

/// In a master playlist: the separate audio rendition in the wanted language, or the variant with the lowest bandwidth.
fn lightest(text: &str, tag: Option<&str>) -> Option<String> {
    let audio: Vec<&str> =
        text.lines().filter(|l| l.starts_with("#EXT-X-MEDIA:") && attr(l, "TYPE") == Some("AUDIO") && attr(l, "URI").is_some()).collect();
    let wanted = tag.and_then(|t| audio.iter().find(|l| attr(l, "LANGUAGE").is_some_and(|x| langs::same(x, t))));
    let default = || audio.iter().find(|l| attr(l, "DEFAULT") == Some("YES"));
    if let Some(l) = wanted.or_else(default).or(audio.first()) {
        return attr(l, "URI").map(String::from);
    }
    let mut best: Option<(u64, &str)> = None;
    let mut bandwidth = None;
    for l in text.lines().map(str::trim) {
        if l.starts_with("#EXT-X-STREAM-INF:") {
            bandwidth = attr(l, "BANDWIDTH").and_then(|b| b.parse().ok());
        } else if !l.is_empty() && !l.starts_with('#') {
            if let Some(b) = bandwidth.take().filter(|b| best.is_none_or(|(m, _)| *b < m)) {
                best = Some((b, l));
            }
        }
    }
    best.map(|(_, u)| u.into())
}

/// The files of a finished, plain playlist. Live, encrypted, byte-range or spliced ones are ffmpeg's job.
fn segment_list(text: &str) -> Option<Vec<String>> {
    let has = |t: &str| text.lines().any(|l| l.trim() == t || l.starts_with(&format!("{t}:")));
    let encrypted = text.lines().any(|l| l.starts_with("#EXT-X-KEY:") && attr(l, "METHOD") != Some("NONE"));
    if !has("#EXT-X-ENDLIST") || has("#EXT-X-BYTERANGE") || has("#EXT-X-DISCONTINUITY") || encrypted {
        return None;
    }
    let maps: Vec<&str> = text.lines().filter(|l| l.starts_with("#EXT-X-MAP:")).collect();
    if maps.len() > 1 || maps.iter().any(|l| attr(l, "BYTERANGE").is_some()) {
        return None;
    }
    let head = maps.first().and_then(|l| attr(l, "URI")).into_iter();
    Some(head.chain(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))).map(String::from).collect())
}

type Pending = mpsc::Receiver<Result<Vec<u8>>>;

/// Fetches `PARALLEL` at a time, hands them over in order, and holds a bounded number in memory.
fn segments(list: Vec<Url>) -> mpsc::Receiver<Pending> {
    let (tx, rx) = mpsc::sync_channel(PARALLEL * 2);
    let (jobs, queue) = mpsc::channel::<(Url, mpsc::Sender<Result<Vec<u8>>>)>();
    let queue = Arc::new(Mutex::new(queue));
    for _ in 0..PARALLEL {
        let queue = queue.clone();
        thread::spawn(move || loop {
            let job = queue.lock().unwrap().recv();
            let Ok((u, reply)) = job else { return };
            let _ = reply.send(get(u.as_str()).map(|r| r.1));
        });
    }
    thread::spawn(move || {
        for u in list {
            let (reply, pending) = mpsc::channel();
            if tx.send(pending).is_err() || jobs.send((u, reply)).is_err() {
                return;
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: &str =
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=900,CODECS=\"a,b\",RESOLUTION=1x1\nbig.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=200\nsmall.m3u8\n";
    const VOD: &str = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4,\na.m4s\n#EXTINF:4,\nb.m4s\n#EXT-X-ENDLIST\n";

    #[test]
    fn reads_attributes() {
        let l = "#EXT-X-MEDIA:TYPE=AUDIO,NAME=\"a, b=c\",URI=\"x.m3u8\",DEFAULT=YES";
        assert_eq!(attr(l, "NAME"), Some("a, b=c"));
        assert_eq!(attr(l, "URI"), Some("x.m3u8"));
        assert_eq!(attr(l, "DEFAULT"), Some("YES"));
        assert_eq!(attr(l, "NOPE"), None);
    }

    /// Addresses as people paste them: spaces, accents, a password. And relative links count from where a redirect ends.
    #[test]
    fn follows_real_world_addresses() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        let asked = thread::spawn(move || {
            let answers = [
                "HTTP/1.1 302 Found\r\nLocation: /new/list.m3u8\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
            ];
            answers.map(|answer| {
                let (mut s, _) = server.accept().unwrap();
                let (mut head, mut b) = (Vec::new(), [0]);
                while !head.ends_with(b"\r\n\r\n") {
                    s.read_exact(&mut b).unwrap();
                    head.push(b[0]);
                }
                s.write_all(answer.as_bytes()).unwrap();
                String::from_utf8(head).unwrap()
            })
        });
        let (end, body) = get(&format!("http://me:secret@{at}/old/é list?a=|x")).unwrap();
        assert_eq!(body, b"ok");
        assert_eq!(end.join("a.ts").unwrap().as_str(), format!("http://me:secret@{at}/new/a.ts"));
        let asked = asked.join().unwrap();
        assert!(asked[0].starts_with("GET /old/%C3%A9%20list?a=|x HTTP/1.1\r\n"), "{}", asked[0]);
        assert!(asked[1].starts_with("GET /new/list.m3u8 HTTP/1.1\r\n"), "{}", asked[1]);
        for a in &asked {
            assert!(a.to_lowercase().contains("\r\nauthorization: basic bwu6c2vjcmv0\r\n"), "{a}");
        }
    }

    /// Answers each connection with the next status, and counts them.
    fn server(answers: &'static [&'static str]) -> (String, thread::JoinHandle<usize>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/a", server.local_addr().unwrap());
        let served = thread::spawn(move || {
            for status in answers {
                let (mut s, _) = server.accept().unwrap();
                let (mut head, mut b) = (Vec::new(), [0]);
                while !head.ends_with(b"\r\n\r\n") {
                    s.read_exact(&mut b).unwrap();
                    head.push(b[0]);
                }
                write!(s, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            answers.len()
        });
        (at, served)
    }

    #[test]
    fn waits_for_the_site_to_allow_the_address() {
        let (at, served) = server(&["403 Forbidden", "403 Forbidden", "206 Partial Content"]);
        assert!(opens(&at, PATIENCE));
        assert_eq!(served.join().unwrap(), 3);
        let (at, _) = server(&["403 Forbidden"]);
        assert!(!opens(&at, Duration::ZERO));
        let (at, _) = server(&["404 Not Found"]);
        assert!(opens(&at, PATIENCE), "only a refusal is worth asking the site again");
    }

    #[test]
    fn takes_the_audio_the_player_found() {
        let two = r#"{"requested_formats":[{"acodec":"none","url":"https://v"},{"acodec":"opus","url":"https://a"}]}"#;
        assert_eq!(found(two).as_deref(), Some("https://a"));
        assert_eq!(found(r#"{"acodec":"aac","url":"https://both"}"#).as_deref(), Some("https://both"));
        assert_eq!(found(r#"{"_type":"playlist","entries":[]}"#), None);
        assert_eq!(found(""), None);
    }

    #[test]
    fn takes_the_lightest_variant() {
        assert_eq!(lightest(MASTER, None).as_deref(), Some("small.m3u8"));
        assert_eq!(lightest(VOD, None), None);
    }

    #[test]
    fn prefers_audio_in_the_wanted_language() {
        let m = format!(
            "{MASTER}#EXT-X-MEDIA:TYPE=AUDIO,LANGUAGE=\"en\",DEFAULT=YES,URI=\"en.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,LANGUAGE=\"pt-BR\",URI=\"pt.m3u8\"\n"
        );
        assert_eq!(lightest(&m, Some("por")).as_deref(), Some("pt.m3u8"));
        assert_eq!(lightest(&m, None).as_deref(), Some("en.m3u8"));
    }

    #[test]
    fn fetches_only_plain_finished_playlists() {
        assert_eq!(segment_list(VOD).unwrap(), ["init.mp4", "a.m4s", "b.m4s"]);
        assert!(segment_list(&VOD.replace("#EXT-X-ENDLIST", "")).is_none(), "live");
        assert!(segment_list(&format!("{VOD}#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n")).is_none(), "encrypted");
        assert!(segment_list(&format!("{VOD}#EXT-X-DISCONTINUITY\n")).is_none(), "spliced");
        assert!(segment_list(&format!("{VOD}#EXT-X-KEY:METHOD=NONE\n")).is_some());
    }
}
