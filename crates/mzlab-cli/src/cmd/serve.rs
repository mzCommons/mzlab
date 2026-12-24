//! `mzlab-cli serve SITE_FOLDER`: the site of the release zip on `127.0.0.1` only, for a PC that cannot run the app (the page needs `.wasm`
//! and OPFS, which `file://` does not give). Read-only GET/HEAD, no listing, no network beyond loopback. It never returns, so it is
//! no MCP tool (`mcp/tools.rs`). Its text is its own `--help` and `docs/agenti/serve.md`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use mzlab_core::error::Error;

use crate::stderr::after_lines;
use crate::Outcome;

pub(crate) const HELP: &str = "mzlab-cli serve: the mzLab site on this PC only, for a browser that cannot open the page from a file.

usage: mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check] [--json]

  SITE_FOLDER   the unzipped release site (`*-sito.zip`): it holds index.html and the .wasm modules
  --port N      a fixed port (default: a free one chosen by the system)
  --open        open the page in the default browser (nothing is opened without it)
  --check       look at the folder and say what would be served; no port is opened (--dry-run is the same)
  --json        serve/1 on stdout: schema, url, port, root, files, listening (false with --check)

Listens on 127.0.0.1 only; answers GET and HEAD for files inside SITE_FOLDER; writes nothing. The URL is the first line of stdout; stop with Ctrl+C.
Exit codes: 0 stopped or checked, 2 usage, 4 folder or index.html missing, 6 the port cannot be opened.
";

/// The content type of a file of the site; wasm needs its own for streaming compilation.
fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" | "csv" | "tsv" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

fn unescape(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' {
            out.push(hex(*b.get(i + 1)?)? * 16 + hex(*b.get(i + 2)?)?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The file a request path names inside `root`, or None (outside the folder, not a file). `/` is index.html.
pub(crate) fn resolve(root: &Path, target: &str) -> Option<PathBuf> {
    let path = target.split(['?', '#']).next()?;
    let path = unescape(path)?;
    if path.contains('\0') || path.contains('\\') {
        return None;
    }
    let mut p = root.to_path_buf();
    let mut any = false;
    for part in path.split('/').filter(|s| !s.is_empty()) {
        if part == ".." || part == "." {
            return None;
        }
        p.push(part);
        any = true;
    }
    if !any {
        p.push("index.html");
    }
    let real = p.canonicalize().ok()?;
    (real.starts_with(root) && real.is_file()).then_some(real)
}

/// A Host header that names this server (loopback and its port): anything else is a page of another site asking through the browser.
fn host_ok(host: &str, port: u16) -> bool {
    [format!("127.0.0.1:{port}"), format!("localhost:{port}")]
        .iter()
        .any(|h| h.eq_ignore_ascii_case(host.trim()))
}

fn reply(s: &mut TcpStream, code: u16, text: &str, ctype: &str, body: &[u8], head_only: bool) {
    let h = format!(
        "HTTP/1.1 {code} {text}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(h.as_bytes());
    if !head_only {
        let _ = s.write_all(body);
    }
}

fn handle(mut s: TcpStream, root: &Path, port: u16) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(60))); // a client that stops reading a big module
    let mut buf = [0u8; 8192];
    let mut n = 0;
    while n < buf.len() {
        match s.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let req = String::from_utf8_lossy(&buf[..n]).into_owned();
    let mut lines = req.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let host = lines
        .find_map(|l| {
            l.split_once(':')
                .filter(|(k, _)| k.eq_ignore_ascii_case("host"))
        })
        .map_or("", |(_, v)| v);
    let text = "text/plain; charset=utf-8";
    if !host_ok(host, port) {
        return reply(
            &mut s,
            421,
            "Misdirected Request",
            text,
            b"wrong host\n",
            false,
        );
    }
    if method != "GET" && method != "HEAD" {
        return reply(
            &mut s,
            405,
            "Method Not Allowed",
            text,
            b"GET only\n",
            false,
        );
    }
    match resolve(root, target).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b))) {
        Some((p, body)) => reply(&mut s, 200, "OK", mime(&p), &body, method == "HEAD"),
        None => reply(
            &mut s,
            404,
            "Not Found",
            text,
            b"not found\n",
            method == "HEAD",
        ),
    }
}

/// Connections answered at the same time; past it a connection waits for its turn.
const AT_ONCE: usize = 256;

/// Answers the connections on `listener` until `stop` is set (checked between connections, so a caller wakes it with one more). Each has its
/// own thread: a browser opens connections it does not use yet, and one of them must not hold the others for the whole read timeout.
pub(crate) fn serve(listener: TcpListener, root: &Path, stop: &AtomicBool) {
    let port = listener.local_addr().map_or(0, |a| a.port());
    let open = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for conn in listener.incoming() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(s) = conn else { continue };
            if open.load(Ordering::SeqCst) >= AT_ONCE {
                handle(s, root, port);
                continue;
            }
            open.fetch_add(1, Ordering::SeqCst);
            let open = &open;
            sc.spawn(move || {
                handle(s, root, port);
                open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
}

fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| {
        d.flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => count_files(&e.path()),
                Ok(t) if t.is_file() => 1,
                _ => 0,
            })
            .sum()
    })
}

fn open_in_browser(url: &str) -> bool {
    let (prog, pre): (&str, &[&str]) = if cfg!(windows) {
        ("cmd", &["/C", "start", ""])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    std::process::Command::new(prog)
        .args(pre)
        .arg(url)
        .spawn()
        .is_ok()
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let (mut folder, mut port, mut open, mut check, mut json) = (None, 0u16, false, false, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(HELP.as_bytes().to_vec()),
            "--open" => open = true,
            "--check" | "--dry-run" => check = true,
            "--json" => json = true,
            "--port" => match it.next().and_then(|v| v.parse().ok()) {
                Some(p) => port = p,
                None => return Outcome::fail("--port needs a number from 0 to 65535"),
            },
            f if !f.starts_with("--") && folder.is_none() => folder = Some(f.to_string()),
            _ => return Outcome::fail(&format!("unknown argument {a}")),
        }
    }
    let Some(folder) = folder else {
        return Outcome::fail("serve needs SITE_FOLDER, the unzipped release site");
    };
    let Ok(root) = Path::new(&folder).canonicalize() else {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", folder));
    };
    if !root.join("index.html").is_file() {
        let p = root.join("index.html").display().to_string();
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", p));
    }
    let files = count_files(&root);
    let line = |url: &str, port: u16, listening: bool| {
        let mut o = mzlab_core::json::Out::default();
        o.raw("{\"schema\":\"serve/1\",\"url\":").str(url);
        o.raw(&format!(",\"port\":{port},\"root\":"))
            .str(&root.display().to_string());
        o.raw(&format!(",\"files\":{files},\"listening\":{listening}}}\n"));
        o.0
    };
    if check {
        let text = if json {
            line("", 0, false)
        } else {
            format!("{} files in {}: ready to serve\n", files, root.display())
        };
        return Outcome::ok(text.into_bytes());
    }
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            let p = format!("127.0.0.1:{port}: {e}");
            return Outcome::fail_error(&Error::new("err.cli.out").with("path", p));
        }
    };
    let port = listener.local_addr().map_or(port, |a| a.port());
    let url = format!("http://127.0.0.1:{port}/");
    let first = if json {
        line(&url, port, true)
    } else {
        format!("{url}\n")
    };
    let mut out = std::io::stdout();
    let said = out.write_all(first.as_bytes()).and_then(|()| out.flush());
    let o = after_lines(Outcome::ok(Vec::new()), said.err());
    if o.code != 0 {
        return o; // nobody would know the address
    }
    eprintln!("serving {} on 127.0.0.1 only; Ctrl+C stops", root.display());
    if open && !open_in_browser(&url) {
        eprintln!("the browser did not open: open {url} by hand");
    }
    serve(listener, &root, &AtomicBool::new(false));
    Outcome::ok(Vec::new())
}
