//! How far the index build of a file has got, for the route `idxprogress?name` the page asks while `lr_index` runs: the phase (the scan table of an
//! mzML, then its decoding; the scans of a maker's sample), `done` of `total` (bytes or scans) and, once, the provisional TIC (`readers::tic_ms1`, the
//! rule of the site) so the chart is drawn before the index exists. The counters only watch what is read: the index is the same bytes.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::idxread::ReadAt;
use mzlab_core::mzidx_spill::Spill;
use mzlab_core::Error;

/// The phases, by the names the page gives the stages of a loading (`progresso.js`, `nativo-fasi.js`).
pub(crate) const SCAN: u8 = 1;
pub(crate) const READ: u8 = 2;
pub(crate) const SCANS: u8 = 3;
pub(crate) const INDEX: u8 = 4;

#[derive(Default)]
pub(crate) struct Progress {
    phase: AtomicU8,
    done: AtomicU64,
    total: AtomicU64,
    /// bytes of the source (an mzML): the page weighs the stages by it
    size: AtomicU64,
    /// `{"rt":[..],"tic":[..]}`, handed out once
    tic: Mutex<Option<String>>,
    /// an mzML: its scans can be asked while it is indexed (`early.rs`)
    pub(crate) scans: std::sync::OnceLock<crate::early::Unindexed>,
}

impl Progress {
    pub(crate) fn set(&self, phase: u8, done: u64, total: u64) {
        self.total.store(total, Ordering::Relaxed);
        self.done.store(done.min(total), Ordering::Relaxed);
        self.phase.store(phase, Ordering::Relaxed);
    }

    pub(crate) fn sized(&self, size: u64) {
        self.size.store(size, Ordering::Relaxed);
    }

    /// The provisional TIC: the MS1 scans in order (every scan when none is MS1).
    pub(crate) fn early(&self, rt: &[f64], tic: &[f64]) {
        if rt.len() < 2 {
            return;
        }
        let list = |v: &[f64]| serde_json::to_string(v).unwrap_or_else(|_| "[]".into());
        let text = format!("{{\"rt\":{},\"tic\":{}}}", list(rt), list(tic));
        *self.tic.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    }

    fn json(&self) -> String {
        let phase = match self.phase.load(Ordering::Relaxed) {
            SCAN => "scan",
            READ => "read",
            SCANS => "scans",
            INDEX => "index",
            _ => "",
        };
        let tic = self.tic.lock().unwrap_or_else(|e| e.into_inner()).take();
        format!(
            "{{\"phase\":\"{phase}\",\"done\":{},\"total\":{},\"size\":{}{}}}",
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
            self.size.load(Ordering::Relaxed),
            tic.map_or(String::new(), |t| format!(",\"tic\":{t}"))
        )
    }
}

/// name -> the progress of its running build.
#[derive(Default)]
pub(crate) struct Board(Mutex<HashMap<String, Arc<Progress>>>);

/// Takes the entry of a build off the board when the build ends, however it ends.
pub(crate) struct Entry<'a> {
    board: &'a Board,
    name: String,
    pub(crate) p: Arc<Progress>,
}

impl Board {
    pub(crate) fn begin(&self, name: &str) -> Entry<'_> {
        let p = Arc::new(Progress::default());
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.insert(name.to_string(), p.clone());
        Entry {
            board: self,
            name: name.to_string(),
            p,
        }
    }

    /// The answer of `idxprogress`: `{}` when no build of `name` runs.
    pub(crate) fn json(&self, name: &str) -> String {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.get(name).map_or("{}".into(), |p| p.json())
    }

    /// The running build of `name`.
    pub(crate) fn of(&self, name: &str) -> Option<Arc<Progress>> {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.get(name).cloned()
    }
}

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        let mut g = self.board.0.lock().unwrap_or_else(|e| e.into_inner());
        if g.get(&self.name).is_some_and(|p| Arc::ptr_eq(p, &self.p)) {
            g.remove(&self.name);
        }
    }
}

/// A source that tells `p` the farthest byte handed out, of `size`, as phase `phase`.
pub(crate) struct Tally<'a, T> {
    inner: T,
    p: &'a Progress,
    phase: u8,
    size: u64,
    at: u64,
    far: u64,
}

impl<'a, T> Tally<'a, T> {
    pub(crate) fn new(inner: T, p: &'a Progress, phase: u8, size: u64) -> Self {
        p.set(phase, 0, size);
        Tally {
            inner,
            p,
            phase,
            size,
            at: 0,
            far: 0,
        }
    }

    fn reached(&mut self, end: u64) {
        if end > self.far {
            self.far = end;
            self.p.set(self.phase, end, self.size);
        }
    }
}

impl<T: Read> Read for Tally<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.at += n as u64;
        self.reached(self.at);
        Ok(n)
    }
}

impl<T: Seek> Seek for Tally<'_, T> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.at = self.inner.seek(pos)?;
        Ok(self.at)
    }
}

impl<T: ReadAt> ReadAt for Tally<'_, T> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.inner.read_at(off, buf)?;
        self.reached(off + buf.len() as u64);
        Ok(())
    }
}

/// The scratch file of a build, which tells `p` how much of what it wrote was read back at least once (phase `INDEX`: the rounds of a file whose peaks
/// pass the budget). A dense range of m/z is read again by each of its rounds, so a repeated read is not counted.
pub(crate) struct Rounds<'a, S> {
    inner: S,
    p: &'a Progress,
    seen: HashSet<u64>,
    written: u64,
    back: u64,
}

impl<'a, S> Rounds<'a, S> {
    pub(crate) fn new(inner: S, p: &'a Progress) -> Self {
        Rounds {
            inner,
            p,
            seen: HashSet::new(),
            written: 0,
            back: 0,
        }
    }
}

impl<S: Spill> Spill for Rounds<'_, S> {
    fn put(&mut self, offset: u64, data: &[u8]) -> Result<(), Error> {
        self.written += data.len() as u64;
        self.inner.put(offset, data)
    }
    fn get(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.inner.get(offset, buf)?;
        if self.seen.insert(offset) {
            self.back += buf.len() as u64;
            self.p.set(INDEX, self.back, self.written);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "idx_progress_tests.rs"]
mod tests;
