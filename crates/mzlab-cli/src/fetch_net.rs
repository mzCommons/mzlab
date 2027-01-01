//! The requests of `file fetch` and of the app's «Open public file»: plain GETs to the hosts of `mzlab_core::publink::HOSTS`, the redirects followed by hand so
//! that each hop is checked too. Nothing of the user goes out: the address holds the public code of the record and nothing else (docs/agenti/public-link.md).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mzlab_core::error::{Error, Result};
use mzlab_core::pack_read::FileSink;
use mzlab_core::publink::{allowed, read, Archive, Check, Record, Remote, Run};

use crate::pack_read_cmd::DirFiles;

#[path = "fetch_zip.rs"]
mod zip;
pub use zip::look;

/// A list of files is text: more than this is not one.
const LIST_MAX: u64 = 64 << 20;
/// The waits before a request is made again (a busy server, a lost connection); a `Retry-After` of the server counts instead, up to a minute.
const WAITS: [u64; 3] = [2, 8, 30];

/// The network, or the invented one of the tests.
pub trait Net {
    /// The body of `url`.
    fn get(&self, url: &str) -> Result<Box<dyn Read>>;
    /// The body of `url` from the byte `from` on.
    fn from(&self, url: &str, from: u64) -> Result<Box<dyn Read>>;
    /// The size of the file at `url`, when its server tells it.
    fn size(&self, url: &str) -> Result<Option<u64>>;
}

pub struct Web {
    agent: ureq::Agent,
    stop: Option<Arc<AtomicBool>>,
}

impl Default for Web {
    fn default() -> Web {
        let b = crate::network::agent("https://")
            .redirects(0)
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(120))
            .user_agent("mzlab (+https://github.com/mzCommons/mzlab)");
        Web {
            agent: b.build(),
            stop: None,
        }
    }
}

fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or(url)
}

/// The failure of one try, and the seconds to wait when another try can help.
struct Failed(Error, Option<u64>);

impl Web {
    /// The desktop dialog can be closed between requests or while waiting for a retry.
    pub fn cancellable(stop: Arc<AtomicBool>) -> Self {
        Self {
            stop: Some(stop),
            ..Self::default()
        }
    }

    fn check_stop(&self) -> Result<()> {
        if self
            .stop
            .as_ref()
            .is_some_and(|s| s.load(Ordering::Relaxed))
        {
            return Err(Error::new("err.publink.cancelled"));
        }
        Ok(())
    }

    fn once(&self, url: &str, from: Option<u64>) -> std::result::Result<ureq::Response, Failed> {
        let mut url = url.to_string();
        let net = |detail: String, url: &str| {
            Error::new("err.publink.net")
                .with("host", host(url))
                .with("detail", detail)
        };
        for _ in 0..6 {
            self.check_stop().map_err(|e| Failed(e, None))?;
            if !allowed(&url) {
                return Err(Failed(
                    Error::new("err.publink.host").with("host", host(&url)),
                    None,
                ));
            }
            let mut ask = self.agent.get(&url);
            if let Some(n) = from {
                ask = ask.set("Range", &format!("bytes={n}-"));
            }
            let r = match ask.call() {
                Ok(r) => r,
                Err(ureq::Error::Status(400 | 401 | 404 | 410, _)) => {
                    return Err(Failed(
                        Error::new("err.publink.missing").with("host", host(&url)),
                        None,
                    ));
                }
                Err(ureq::Error::Status(429 | 503, r)) => {
                    let wait = r
                        .header("retry-after")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    return Err(Failed(
                        Error::new("err.publink.busy").with("host", host(&url)),
                        Some(wait),
                    ));
                }
                Err(ureq::Error::Status(c, _)) => {
                    return Err(Failed(
                        net(format!("HTTP {c}"), &url),
                        (c >= 500).then_some(0),
                    ));
                }
                Err(e) => return Err(Failed(net(e.to_string(), &url), Some(0))),
            };
            if !(300..400).contains(&r.status()) {
                // a server that sends the whole file has not understood the question
                if from.is_some_and(|n| n > 0) && r.status() != 206 {
                    return Err(Failed(
                        Error::new("err.publink.whole").with("host", host(&url)),
                        None,
                    ));
                }
                return Ok(r);
            }
            let to = r.header("location").unwrap_or("");
            url = if to.starts_with('/') && !to.starts_with("//") {
                format!("https://{}{to}", host(&url))
            } else {
                to.to_string()
            };
        }
        Err(Failed(net("too many redirects".into(), &url), None))
    }
}

impl Web {
    fn ask(&self, url: &str, from: Option<u64>) -> Result<ureq::Response> {
        for wait in WAITS {
            match self.once(url, from) {
                Ok(r) => return Ok(r),
                Err(Failed(e, None)) => return Err(e),
                Err(Failed(_, Some(asked))) => {
                    let seconds = asked.clamp(wait, 60);
                    if self.stop.is_none() {
                        std::thread::sleep(Duration::from_secs(seconds));
                    } else {
                        for _ in 0..seconds * 10 {
                            self.check_stop()?;
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                }
            }
        }
        self.once(url, from).map_err(|f| f.0)
    }
}

impl Net for Web {
    fn get(&self, url: &str) -> Result<Box<dyn Read>> {
        Ok(Box::new(self.ask(url, None)?.into_reader()))
    }
    fn from(&self, url: &str, from: u64) -> Result<Box<dyn Read>> {
        Ok(Box::new(self.ask(url, Some(from))?.into_reader()))
    }
    fn size(&self, url: &str) -> Result<Option<u64>> {
        // the head of a plain GET, its body left: not every archive answers HEAD
        let r = self.ask(url, None)?;
        Ok(r.header("content-length").and_then(|n| n.parse().ok()))
    }
}

/// The record that `text` names, with its whole list of files.
pub fn list(net: &dyn Net, text: &str) -> Result<Record> {
    let mut r = Record::new(read(text)?);
    while let Some(url) = r.ask() {
        let mut body = Vec::new();
        net.get(&url)?
            .take(LIST_MAX)
            .read_to_end(&mut body)
            .map_err(|e| lost(&url, &e))?;
        r.take(&body)?;
    }
    Ok(r)
}

fn lost(url: &str, e: &std::io::Error) -> Error {
    Error::new("err.publink.net")
        .with("host", host(url))
        .with("detail", e)
}

fn one(
    net: &dyn Net,
    f: &Remote,
    sink: &mut dyn FileSink,
    stop: &AtomicBool,
    on: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut body = net.get(&f.url)?;
    let mut check = Check::new(f);
    let mut buf = vec![0u8; 256 << 10];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(Error::new("err.publink.cancelled"));
        }
        let n = body.read(&mut buf).map_err(|e| lost(&f.url, &e))?;
        if n == 0 {
            return check.end();
        }
        check.add(&buf[..n])?;
        sink.write(&buf[..n])?;
        on(n as u64);
    }
}

/// Downloads the files of `runs` into `sink`, each kept only when it is whole. `on` gets the bytes as they come.
pub fn save(
    net: &dyn Net,
    r: &Record,
    runs: &[Run],
    sink: &mut dyn FileSink,
    stop: &AtomicBool,
    on: &mut dyn FnMut(u64),
) -> Result<()> {
    let files = || runs.iter().flat_map(|r| &r.files);
    sink.room(files().filter_map(|f| f.bytes).sum())?;
    if let Some(far) = r.far() {
        return zip::save(net, far, &files().collect::<Vec<_>>(), sink, stop, on);
    }
    for (i, f) in files().enumerate() {
        if i > 0 && r.link.archive == Archive::Massive {
            std::thread::sleep(PAUSE);
        }
        sink.begin(&f.path)?;
        let done = one(net, f, sink, stop, on);
        sink.end(done.is_ok())?;
        done?;
    }
    Ok(())
}

/// The same into the folder `root`, for the app: a file already there, whole as far as its size tells, is not asked again.
/// Gives what to open: the folder of a `.d` or `.raw` run, the files of any other.
pub fn save_in(
    net: &dyn Net,
    r: &Record,
    runs: &[Run],
    root: &Path,
    stop: &AtomicBool,
    on: &mut dyn FnMut(u64),
) -> Result<Vec<PathBuf>> {
    let there = |f: &Remote| {
        std::fs::metadata(root.join(&f.path))
            .is_ok_and(|m| m.len() > 0 && f.bytes.is_none_or(|n| n == m.len()))
    };
    let mut left = Vec::new();
    let mut paths = Vec::new();
    for x in runs {
        for f in &x.files {
            if there(f) {
                on(f.bytes.unwrap_or(0));
            } else {
                left.push(f.clone());
            }
        }
    }
    let left = [Run {
        name: String::new(),
        known: true,
        files: left,
    }];
    let mut sink = DirFiles {
        root: root.to_path_buf(),
        cur: None,
    };
    save(net, r, &left, &mut sink, stop, on)?;
    for x in runs {
        let folder = root.join(&x.name);
        if folder.is_dir() {
            paths.push(folder);
        } else {
            paths.extend(x.files.iter().map(|f| root.join(&f.path)));
        }
    }
    Ok(paths)
}

/// MassIVE answers «too many requests» to files asked one right after the other.
const PAUSE: Duration = if cfg!(test) {
    Duration::ZERO
} else {
    Duration::from_secs(1)
};

#[test]
fn cancelled_dialog_stops_before_request_or_retry() {
    let stop = Arc::new(AtomicBool::new(false));
    let web = Web::cancellable(stop.clone());
    stop.store(true, Ordering::Relaxed);
    // A blocked host would give a different error if a new attempt reached URL validation.
    let err = web.size("https://example.invalid/").unwrap_err();
    assert!(err.to_json().contains("err.publink.cancelled"));
}
