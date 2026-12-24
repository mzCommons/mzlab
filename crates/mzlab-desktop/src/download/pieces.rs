//! The pieces of a package over the network, the same way as the page (`mzlab/web/libreria-rete.js`): the bytes are counted as they arrive, a line that drops
//! or stays silent is asked again after `Source::waits` from the byte it reached, and once the line has shown `FAST` bytes a second `LANES` pieces come together
//! (one at a time on a slow line, so that a closed app loses little). A checked piece goes into the folder at once: the next try starts from what is there.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

use super::{check_cancel, sha256_hex, DlError, Piece, LIBS_DIR};
use crate::libraries::Folder;
use crate::update::Source;

const LANES: usize = 4;
const FAST: f64 = 2e6;
/// Times a piece with the wrong SHA-256 is asked in all.
const TRIES: usize = 2;

enum News {
    /// Bytes of piece `.0` that are here; `.2` = the line is down and the piece waits for its next try.
    Bytes(usize, u64, bool),
    End(usize, Result<(), DlError>),
}

/// True if the file of the folder is already the piece (size and SHA-256).
fn piece_ok(folder: &Folder, rel: &str, p: &Piece) -> bool {
    match folder.stat(rel) {
        Ok(e) if e.size == p.size => folder
            .read(rel, 0, p.size)
            .is_ok_and(|b| sha256_hex(&b) == p.sha256),
        _ => false,
    }
}

/// `ms` milliseconds, or less when the user cancels.
fn pause(ms: u64, cancel: &AtomicBool) -> Result<(), DlError> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        check_cancel(cancel)?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(Duration::from_millis(50)));
    }
}

fn fetch(
    src: &dyn Source,
    p: &Piece,
    cancel: &AtomicBool,
    here: &dyn Fn(u64, bool),
) -> Result<Vec<u8>, DlError> {
    let rel = format!("{LIBS_DIR}{}", p.file);
    let waits = src.waits();
    let mut buf: Vec<u8> = Vec::new();
    let (mut best, mut tried, mut wrong) = (0, 0, 0);
    loop {
        let got = src.get_from(&rel, buf.len() as u64, p.size + 1, &mut |at, b| {
            buf.truncate(at as usize);
            buf.extend_from_slice(b);
            here((buf.len() as u64).min(p.size), false);
            check_cancel(cancel).is_ok()
        });
        check_cancel(cancel)?;
        let lost = match got {
            Ok(()) if buf.len() as u64 >= p.size => {
                if buf.len() as u64 == p.size && sha256_hex(&buf) == p.sha256 {
                    return Ok(buf);
                }
                wrong += 1;
                if wrong >= TRIES {
                    return Err(DlError::new("lib.dl.err.hash", p.file.clone()));
                }
                buf.clear();
                best = 0;
                here(0, false);
                continue;
            }
            // a source without waits (the release zip, a map) has no line that can drop: what it gives is all there is
            Ok(()) if waits.is_empty() => {
                return Err(DlError::new("lib.dl.err.hash", p.file.clone()));
            }
            Ok(()) => DlError::new("lib.dl.err.offline", "short answer"),
            Err(e) if e.key == "update.error.offline" => {
                DlError::new("lib.dl.err.offline", e.detail)
            }
            Err(e) => {
                let busy = e.detail.starts_with('5') || e.detail == "429";
                let e = DlError::new("lib.dl.err.http", e.detail);
                if !busy {
                    return Err(e);
                }
                e
            }
        };
        if buf.len() > best {
            (best, tried) = (buf.len(), 0);
        }
        let Some(ms) = waits.get(tried) else {
            return Err(lost);
        };
        here(buf.len() as u64, true);
        pause(*ms, cancel)?;
        tried += 1;
    }
}

fn one(
    folder: &Folder,
    src: &dyn Source,
    (i, p, rel): (usize, &Piece, String),
    cancel: &AtomicBool,
    tx: &Sender<News>,
) -> Result<(), DlError> {
    if piece_ok(folder, &rel, p) {
        return Ok(());
    }
    let data = fetch(src, p, cancel, &|n, waiting| {
        let _ = tx.send(News::Bytes(i, n, waiting));
    })?;
    folder
        .put(&rel, 0, data.len() as u64, &data)
        .map(|_| ())
        .map_err(|e| DlError::io(e.key))
}

/// Brings every piece of `list` into the folder under `rel(i)`. `say(pieces done, bytes, waiting)` is called at every piece and at most every 150 ms between them.
/// After a failure no other piece starts; the ones on their way are finished and kept.
pub(super) fn fetch_all(
    folder: &Folder,
    src: &dyn Source,
    list: &[Piece],
    rel: &dyn Fn(usize) -> String,
    cancel: &AtomicBool,
    say: &mut dyn FnMut(usize, u64, bool),
) -> Result<(), DlError> {
    let (tx, rx) = channel();
    let (mut got, mut waits) = (vec![0u64; list.len()], vec![false; list.len()]);
    let (mut next, mut going, mut done, mut came) = (0, 0, 0, 0u64);
    let mut failed = None;
    let (t0, mut last) = (Instant::now(), Instant::now());
    say(0, 0, false);
    std::thread::scope(|s| loop {
        let fast = came > 256 << 10 && came as f64 / t0.elapsed().as_secs_f64() >= FAST;
        while failed.is_none()
            && check_cancel(cancel).is_ok()
            && next < list.len()
            && going < if fast { LANES } else { 1 }
        {
            let (i, tx) = (next, tx.clone());
            let job = (i, &list[i], rel(i));
            s.spawn(move || {
                let r = one(folder, src, job, cancel, &tx);
                let _ = tx.send(News::End(i, r));
            });
            next += 1;
            going += 1;
        }
        if going == 0 {
            break;
        }
        let Ok(news) = rx.recv() else { break };
        let mut now = last.elapsed() >= Duration::from_millis(150);
        match news {
            News::Bytes(i, n, waiting) => {
                came += n.saturating_sub(got[i]);
                now |= waiting;
                (got[i], waits[i]) = (n, waiting);
            }
            News::End(i, r) => {
                going -= 1;
                waits[i] = false;
                match r {
                    Ok(()) => {
                        done += 1;
                        got[i] = list[i].size;
                        now = true;
                    }
                    Err(e) => failed = failed.take().or(Some(e)),
                }
            }
        }
        if now {
            last = Instant::now();
            let down = waits.iter().filter(|w| **w).count();
            say(done, got.iter().sum(), down > 0 && down == going);
        }
    });
    failed.map_or_else(|| check_cancel(cancel), Err)
}
