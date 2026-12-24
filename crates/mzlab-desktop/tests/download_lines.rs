//! The pieces of a package over a line that drops, is slow to answer or answers with an error (`download/pieces.rs`), against the local server of `dl_serve`.
//! The page has the same tests in tests/test_libreria_rete.py. Every byte is invented.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzlab_desktop::download::*;
use mzlab_desktop::libraries::Folder;
use mzlab_desktop::update::{sha256_hex, Http};

#[allow(dead_code)] // each test file uses part of it
mod dl_serve;
use dl_serve::*;

const PIECE: usize = 300_000;

/// A package of `n` pieces with no index to build: a head of the format and filler.
fn package(n: usize) -> (Package, Vec<Vec<u8>>) {
    let mut all: Vec<u8> = (0..n * PIECE).map(|i| (i / 7 % 251) as u8).collect();
    all[..8].copy_from_slice(&[b'M', b'Z', b'L', b'B', 1, 0, 1, 0]);
    let pieces: Vec<Vec<u8>> = all.chunks(PIECE).map(|c| c.to_vec()).collect();
    let pkg = Package {
        id: "line-pos".into(),
        name: "Line".into(),
        version: "1".into(),
        sha256: sha256_hex(&all),
        size: all.len() as u64,
        reader_min: 1,
        spectra: 1,
        peaks: 1,
        polarity: 1,
        transport: None,
        index: None,
        full: None,
        pieces: pieces
            .iter()
            .enumerate()
            .map(|(i, p)| Piece {
                file: format!("line-pos/{i:03}.bin"),
                size: p.len() as u64,
                sha256: sha256_hex(p),
            })
            .collect(),
    };
    (pkg, pieces)
}

fn index(path: &str) -> usize {
    path[path.len() - 7..path.len() - 4].parse().unwrap()
}

type Outcome = (Result<(), DlError>, Vec<Progress>, tempfile::TempDir);

fn download(srv: &Server, pkg: &Package, waits: &[u64]) -> Outcome {
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port)).with_waits(waits);
    let mut seen = Vec::new();
    let r = download_package(&folder, &src, pkg, &no_cancel(), &mut |p| seen.push(p));
    (r, seen, t)
}

fn installed(t: &tempfile::TempDir, pkg: &Package) -> bool {
    std::fs::read(t.path().join("L/line-pos.mzlib")).is_ok_and(|b| sha256_hex(&b) == pkg.sha256)
}

#[test]
fn a_dropped_line_continues_from_the_byte_it_reached() {
    let (pkg, pieces) = package(1);
    let srv = serve(Box::new(move |_, n| {
        if n < 5 {
            Reply::Cut(pieces[0].clone(), 50_000)
        } else {
            Reply::Body(pieces[0].clone())
        }
    }));
    let (r, seen, t) = download(&srv, &pkg, &[5, 5]); // more drops than waits: each one brought new bytes
    r.unwrap();
    assert!(installed(&t, &pkg));
    assert_eq!(
        *srv.from.lock().unwrap(),
        [0, 50_000, 100_000, 150_000, 200_000]
    );
    assert!(seen.iter().any(|p| p.waiting), "the page is told");
    let last = seen.last().unwrap();
    assert_eq!((last.bytes, last.piece, last.waiting), (pkg.size, 1, false));
}

#[test]
fn a_line_that_brings_nothing_gives_up_and_keeps_the_other_pieces() {
    let (pkg, pieces) = package(3);
    let srv = serve(Box::new(move |path, _| match index(path) {
        1 => Reply::Drop,
        i => Reply::Body(pieces[i].clone()),
    }));
    let (r, _, t) = download(&srv, &pkg, &[5, 5, 5, 5]);
    assert_eq!(r.unwrap_err().key, "lib.dl.err.offline");
    assert_eq!(
        srv.hits.lock().unwrap()["/static/librerie/line-pos/001.bin"],
        5
    );
    assert!(t.path().join("L/.mzlab/line-pos.000.piece").exists());
    assert!(!t.path().join("L/line-pos.mzlib").exists());
}

#[test]
fn a_busy_server_is_asked_again_and_a_missing_piece_is_not() {
    let (pkg, pieces) = package(1);
    let srv = serve(Box::new(move |_, n| {
        if n < 3 {
            Reply::Status(503)
        } else {
            Reply::Body(pieces[0].clone())
        }
    }));
    let (r, _, t) = download(&srv, &pkg, &[5, 5]);
    r.unwrap();
    assert!(installed(&t, &pkg));
    let srv = serve(Box::new(|_, _| Reply::Status(404)));
    let (r, _, _) = download(&srv, &pkg, &[5, 5]);
    assert_eq!(r.unwrap_err().key, "lib.dl.err.http");
    assert_eq!(srv.from.lock().unwrap().len(), 1);
}

/// Six pieces, each answered after a while: on a fast line four are asked together, and the numbers of the page end at the whole.
#[test]
fn pieces_come_together_on_a_fast_line() {
    let (pkg, pieces) = package(6);
    let open = Arc::new(Mutex::new((0, 0)));
    let o = open.clone();
    let srv = serve(Box::new(move |path, _| {
        if index(path) > 0 {
            let mut x = o.lock().unwrap();
            x.0 += 1;
            x.1 = x.1.max(x.0);
            drop(x);
            std::thread::sleep(Duration::from_millis(60));
            o.lock().unwrap().0 -= 1;
        }
        Reply::Body(pieces[index(path)].clone())
    }));
    let (r, seen, t) = download(&srv, &pkg, &[5]);
    r.unwrap();
    assert!(installed(&t, &pkg));
    assert!(open.lock().unwrap().1 > 1, "{:?}", open.lock().unwrap());
    assert_eq!((seen[0].bytes, seen[0].total), (0, pkg.size));
    assert_eq!(seen.last().unwrap().bytes, pkg.size);
}

#[test]
fn cancel_stops_a_wait_at_once() {
    let (pkg, _) = package(1);
    let srv = serve(Box::new(|_, _| Reply::Drop));
    let t = tempfile::tempdir().unwrap();
    let folder = Folder::new(t.path().join("L"));
    let src = Http::with_base(&format!("http://127.0.0.1:{}/", srv.port)).with_waits(&[60_000]);
    let cancel = no_cancel();
    let t0 = std::time::Instant::now();
    let r = download_package(&folder, &src, &pkg, &cancel, &mut |p| {
        if p.waiting {
            cancel.store(true, Ordering::Relaxed);
        }
    });
    assert_eq!(r.unwrap_err().key, "lib.dl.err.cancelled");
    assert!(t0.elapsed() < Duration::from_secs(10));
}
