//! The checksum of a cached index (`<entry>.mzidx.sum`). An index can be larger than its file, and it is checked at every call: one SHA-256 of it all keeps
//! one core busy for seconds on a processor with no SHA instructions. So the file is read front to back in pieces, each hashed on the thread that read it,
//! and the checksum is the SHA-256 of the length and of the hashes of the pieces in order.

use std::io::{Read, Result, Write};
use std::sync::Mutex;

use mzlab_core::budget::{sha256, sha256_hex, sha256_hex_read};

/// The length of a piece. A new length needs a new `TAG`.
const PIECE: usize = 4 << 20;
/// What a checksum taken in pieces starts with; one without it is the plain SHA-256 that earlier versions wrote.
const TAG: &str = "sha256-4MiB:";
/// More threads than this wait for the disk.
const THREADS_MAX: usize = 8;

/// The file being read `piece` bytes at a time, and how many pieces and bytes were taken from it.
struct Source<R> {
    r: R,
    piece: usize,
    pieces: usize,
    bytes: u64,
}

impl<R: Read> Source<R> {
    /// The next piece in `buf` and its place; `None` at the end.
    fn next(&mut self, buf: &mut Vec<u8>) -> Result<Option<usize>> {
        buf.clear();
        let n = (&mut self.r).take(self.piece as u64).read_to_end(buf)?;
        if n == 0 {
            return Ok(None);
        }
        self.pieces += 1;
        self.bytes += n as u64;
        Ok(Some(self.pieces - 1))
    }
}

/// The final checksum from `(bytes, piece_hashes)` in order.
fn finish(bytes: u64, mut all: Vec<(usize, [u8; 32])>) -> String {
    all.sort_unstable_by_key(|(k, _)| *k);
    let mut list = bytes.to_le_bytes().to_vec();
    list.extend(all.iter().flat_map(|(_, h)| h));
    format!("{TAG}{}", sha256_hex(&list))
}

/// The checksum of everything `r` gives in pieces of `piece` bytes, the same with any number of `threads`.
fn sum_on<R: Read + Send>(r: R, piece: usize, threads: usize) -> Result<String> {
    let source = Mutex::new(Source {
        r,
        piece,
        pieces: 0,
        bytes: 0,
    });
    let work = || -> Result<Vec<(usize, [u8; 32])>> {
        let (mut buf, mut out) = (Vec::with_capacity(piece), Vec::new());
        loop {
            // the lock covers the read alone: the disk sees one reader going forward
            let got = source
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .next(&mut buf)?;
            match got {
                Some(k) => out.push((k, sha256(&buf))),
                None => return Ok(out),
            }
        }
    };
    let all = std::thread::scope(|s| {
        let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut all = work()?;
        for t in others {
            all.extend(
                t.join()
                    .map_err(|_| std::io::Error::other("a checksum thread stopped"))??,
            );
        }
        Ok::<_, std::io::Error>(all)
    })?;
    let bytes = source.into_inner().unwrap_or_else(|e| e.into_inner()).bytes;
    Ok(finish(bytes, all))
}

/// Copies `r` into `w` in `PIECE` chunks while computing the exact checksum `sum` produces (one pass, 4 MiB buffer).
pub(crate) fn copy_and_sum(r: impl Read, mut w: impl Write) -> Result<String> {
    let mut src = Source {
        r,
        piece: PIECE,
        pieces: 0,
        bytes: 0,
    };
    let (mut buf, mut all) = (Vec::with_capacity(PIECE), Vec::new());
    while let Some(k) = src.next(&mut buf)? {
        w.write_all(&buf)?;
        all.push((k, sha256(&buf)));
    }
    w.flush()?;
    Ok(finish(src.bytes, all))
}

/// Writes `src` to `entry` and its checksum to `sum_dst` atomically via `tmp`/`tmp_sum` (`in_place`: `tmp == src`, no copy).
pub(crate) fn write_entry(
    (src, tmp, entry): (&std::path::Path, &std::path::Path, &std::path::Path),
    (tmp_sum, sum_dst): (&std::path::Path, &std::path::Path),
    in_place: bool,
) -> Result<()> {
    let made = std::fs::File::open(src)
        .and_then(|r| {
            if in_place {
                sum(r)
            } else {
                std::fs::File::create(tmp).and_then(|w| copy_and_sum(r, w))
            }
        })
        .and_then(|s| std::fs::write(tmp_sum, s))
        .and_then(|_| std::fs::rename(tmp_sum, sum_dst))
        .and_then(|_| std::fs::rename(tmp, entry));
    if made.is_err() {
        let _ = (std::fs::remove_file(tmp), std::fs::remove_file(tmp_sum));
    }
    made
}

/// The checksum of an entry just written.
pub(crate) fn sum(r: impl Read + Send) -> Result<String> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    sum_on(r, PIECE, cores.min(THREADS_MAX))
}

/// Are the bytes `r` gives the ones `want` (the text of the checksum file) was taken from?
pub(crate) fn holds(r: impl Read + Send, want: &str) -> Result<bool> {
    let want = want.trim();
    let got = if want.starts_with(TAG) {
        sum(r)?
    } else {
        sha256_hex_read(r)?
    };
    Ok(got == want)
}

#[cfg(test)]
#[path = "idx_sum_tests.rs"]
mod tests;
