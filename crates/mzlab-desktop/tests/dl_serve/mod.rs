//! The local HTTP server of the download tests: it answers each path with a body, a status or a dropped connection.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use mzlab_desktop::download::Package;

pub enum Reply {
    Body(Vec<u8>),
    /// The length of the whole answer is declared and the line drops after so many bytes of it.
    Cut(Vec<u8>, usize),
    Drop,
    Status(u16),
}

pub type Behave = Box<dyn Fn(&str, usize) -> Reply + Send + Sync>;

pub struct Server {
    pub port: u16,
    pub hits: Arc<Mutex<HashMap<String, usize>>>,
    /// First byte asked by each request, in order (0 without a `Range`).
    pub from: Arc<Mutex<Vec<usize>>>,
}

pub fn serve(behave: Behave) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let hits: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    let from: Arc<Mutex<Vec<usize>>> = Arc::default();
    let (h2, f2, behave) = (hits.clone(), from.clone(), Arc::new(behave));
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let (h2, f2, behave) = (h2.clone(), f2.clone(), behave.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split(' ').nth(1).unwrap_or("/").to_string();
                let hit = {
                    let mut m = h2.lock().unwrap();
                    let e = m.entry(path.clone()).or_insert(0);
                    *e += 1;
                    *e
                };
                let at = req
                    .to_ascii_lowercase()
                    .split_once("range: bytes=")
                    .and_then(|x| x.1.split_once('-')?.0.parse::<usize>().ok())
                    .unwrap_or(0);
                f2.lock().unwrap().push(at);
                let part = |c: &mut std::net::TcpStream, b: &[u8], n: usize| {
                    let total = b.len();
                    let (what, b) = if at > 0 && at < total {
                        (
                            format!(
                                "206 Partial Content\r\nContent-Range: bytes {at}-{}/{total}",
                                total - 1
                            ),
                            &b[at..],
                        )
                    } else {
                        ("200 OK".into(), b)
                    };
                    let head = format!(
                        "HTTP/1.1 {what}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        b.len()
                    );
                    let _ = c.write_all(head.as_bytes());
                    let _ = c.write_all(&b[..n.min(b.len())]);
                };
                match behave(&path, hit) {
                    Reply::Cut(b, n) => part(&mut c, &b, n),
                    Reply::Body(b) => {
                        part(&mut c, &b, b.len());
                    }
                    Reply::Status(s) => {
                        let _ = c.write_all(
                            format!(
                                "HTTP/1.1 {s} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            )
                            .as_bytes(),
                        );
                    }
                    Reply::Drop => {}
                }
            });
        }
    });
    Server { port, hits, from }
}

pub fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

pub fn pieces_of(pkg: &Package, bodies: Vec<Vec<u8>>) -> Behave {
    let map: HashMap<String, Vec<u8>> = pkg
        .pieces
        .iter()
        .zip(bodies)
        .map(|(p, b)| (format!("/static/librerie/{}", p.file), b))
        .collect();
    Box::new(move |path, _| {
        map.get(path)
            .cloned()
            .map_or(Reply::Status(404), Reply::Body)
    })
}
