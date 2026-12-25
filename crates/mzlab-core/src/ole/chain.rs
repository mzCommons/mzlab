//! The bytes of an OLE2 file: read at offsets, by sector and by chain. Every length is cut at the end of the file, and a chain at the sectors it can have.

use super::{Ole, END};
use crate::idxread::ReadAt;

/// The bytes of the file, read at offsets (a `Vec<u8>` is one too).
pub(super) struct Src(
    pub(super) std::cell::RefCell<Box<dyn ReadAt>>,
    pub(super) u64,
);

impl Src {
    pub(super) fn len(&self) -> u64 {
        self.1
    }

    /// Up to `n` bytes at `off`, cut at the end of the file (a read that fails gives what a cut file would: nothing).
    #[inline(never)]
    pub(super) fn read(&self, off: u64, n: usize) -> Vec<u8> {
        let mut b = Vec::new();
        self.read_into(off, n, &mut b);
        b
    }

    /// `read` at the end of `out`; false when the file could not be read there.
    fn read_into(&self, off: u64, n: usize, out: &mut Vec<u8>) -> bool {
        let end = off.saturating_add(n as u64).min(self.1);
        let (had, len) = (
            out.len(),
            usize::try_from(end.saturating_sub(off)).unwrap_or(n),
        );
        out.resize(had + len, 0);
        let ok = len == 0
            || out
                .get_mut(had..)
                .is_some_and(|b| self.0.borrow_mut().read_at(off, b).is_ok());
        if !ok {
            out.truncate(had);
        }
        ok
    }
}

impl Ole {
    pub(super) fn sector(&self, sid: u32) -> Vec<u8> {
        let off = (sid as u64)
            .saturating_add(1)
            .saturating_mul(self.ss as u64);
        self.src.read(off, self.ss)
    }

    pub(super) fn len(&self) -> usize {
        usize::try_from(self.src.len()).unwrap_or(usize::MAX)
    }

    /// The sectors of the chain from `start`, up to `cap` bytes: a chain is at most as long as the file has sectors, so a loop ends after one pass.
    /// Sectors that follow each other in the file are read together: a writer lays a long stream in few such runs.
    pub(super) fn chain_bytes(&self, start: u32, cap: usize) -> Vec<u8> {
        let (mut out, mut sid, mut left) = (
            Vec::new(),
            start,
            self.fat.len().min(self.len() / self.ss) + 1,
        );
        while sid < END && out.len() < cap && left > 0 {
            let most = left.min((cap - out.len()).div_ceil(self.ss));
            let (mut n, mut next) = (0usize, sid);
            while n < most && u64::from(next) == u64::from(sid) + n as u64 {
                n += 1;
                next = self.fat.get(next as usize).copied().unwrap_or(END);
            }
            let at = |k: usize| (u64::from(sid) + 1 + k as u64).saturating_mul(self.ss as u64);
            if !self.src.read_into(at(0), n * self.ss, &mut out) {
                // a part of the disk that does not read costs its own sectors only
                (0..n).for_each(|k| {
                    self.src.read_into(at(k), self.ss, &mut out);
                });
            }
            (sid, left) = (next, left - n);
        }
        out
    }
}
