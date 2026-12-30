//! Where a link of the page may go. The app window shows only the app: a link to the outside (`target="_blank"`, `window.open`, a plain
//! navigation) is handed to the system's default browser, anything else foreign is refused. Pure rule here; the Tauri glue is in `startup.rs`.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// What to do with a URL the page asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// One of the app's own addresses: the webview loads it.
    Stay,
    /// A web or mail link: the system opens it, the webview does not.
    Outside(String),
    /// Any other scheme (`file:`, `javascript:`, a program's own protocol): nothing happens, it is logged.
    Refuse,
}

/// Hosts the app itself is served from (the page, the engine protocol, Tauri's IPC), on every system.
const OWN_HOSTS: [&str; 4] = [
    "tauri.localhost",
    "mzlab.localhost",
    "ipc.localhost",
    "localhost",
];

pub fn decide(url: &str) -> Verdict {
    if url.is_empty() || url.chars().any(|c| c.is_control() || c == ' ') {
        return Verdict::Refuse;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return Verdict::Refuse;
    };
    match scheme.to_ascii_lowercase().as_str() {
        "tauri" | "mzlab" | "ipc" | "about" | "blob" | "data" => Verdict::Stay,
        "http" | "https" => match host(rest) {
            Some(h) if OWN_HOSTS.contains(&h.as_str()) => Verdict::Stay,
            Some(_) => Verdict::Outside(url.to_string()),
            None => Verdict::Refuse,
        },
        "mailto" if rest.contains('@') => Verdict::Outside(url.to_string()),
        _ => Verdict::Refuse,
    }
}

/// The origins of the app's own page and engine protocol on every system (Linux and macOS custom schemes, Windows `http(s)://<scheme>.localhost`).
const APP_ORIGINS: [&str; 6] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
    "mzlab://localhost",
    "http://mzlab.localhost",
    "https://mzlab.localhost",
];

/// The origin of the page on this system: what an `mzlab://` answer names when the request carries no `Origin`.
pub const PAGE_ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The `Access-Control-Allow-Origin` of an `mzlab://` answer for a request with this `Origin` header: the app's own origin, never `*`.
/// `None`: a foreign (or opaque `null`) origin, which the engine refuses without running the route (S2 of the security study).
pub fn allow_origin(origin: Option<&str>) -> Option<&str> {
    match origin {
        None => Some(PAGE_ORIGIN),
        Some(o) => APP_ORIGINS
            .iter()
            .copied()
            .find(|a| a.eq_ignore_ascii_case(o)),
    }
}

/// The host of `//user@host:port/path`, lower case; None when there is none.
fn host(rest: &str) -> Option<String> {
    let after = rest.strip_prefix("//")?;
    let authority = after.split(['/', '?', '#']).next()?;
    let hostport = authority.rsplit('@').next()?;
    let h = if let Some(v6) = hostport.strip_prefix('[') {
        v6.split(']').next()?
    } else {
        hostport.split(':').next()?
    };
    (!h.is_empty()).then(|| h.to_ascii_lowercase())
}

/// Tests only: with `MZLAB_OPEN_LOG=<file>` the URL is appended to that file and no program is started.
fn test_log() -> Option<PathBuf> {
    std::env::var_os("MZLAB_OPEN_LOG").map(PathBuf::from)
}

/// The system's command that opens `url` with its default handler; the URL is one argument, never a shell line.
#[cfg(target_os = "macos")]
fn command(url: &str) -> Command {
    let mut c = Command::new("/usr/bin/open");
    c.arg(url);
    c
}

#[cfg(target_os = "windows")]
fn command(url: &str) -> Command {
    // not `cmd /c start`: no shell reads the URL
    let mut c = Command::new("rundll32.exe");
    c.arg("url.dll,FileProtocolHandler").arg(url);
    c
}

#[cfg(all(unix, not(target_os = "macos")))]
fn command(url: &str) -> Command {
    let mut c = crate::sys_command::system("xdg-open");
    c.arg(url);
    c
}

/// Opens a file mzLab wrote with the app its kind belongs to.
pub fn open_file(path: &std::path::Path) -> std::io::Result<()> {
    command(&path.to_string_lossy())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Hands a URL that `decide` called `Outside` to the system's default handler.
pub fn open_outside(url: &str) -> std::io::Result<()> {
    if !matches!(decide(url), Verdict::Outside(_)) {
        return Err(std::io::Error::other("not an outside link"));
    }
    if let Some(log) = test_log() {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)?;
        return writeln!(f, "{url}");
    }
    command(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
