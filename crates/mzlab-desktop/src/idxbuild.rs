//! Native builder of the `.mzidx` (`mzlab-core::mzidx`, the same code as the site's Rust workers): the source file is memory-mapped (`memmap2`),
//! the builds of several files run on a `rayon` thread pool (as many threads as cores minus one, at most 4: the window keeps its core), and the
//! index is written to the cache folder of the app as `<name>.mzidx` (first as `.mzidx.part`, then renamed; the peaks past the budget wait in
//! `<name>.mzidx.sp.part`, removed at the end). The page asks over `mzlab://`:
//! `idx/build` (POST, body = the scan table, see `decode_inputs`), `idx/read` (the index in pieces, to put it in the archive of the page), `idx/remove`.
//! «Cancel» of the loading (`lr_cancel`, `cancel`) stops the builds of a name at their next read or write and leaves no file of them, as on the site.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::idxread::ReadAt;
use mzlab_core::mzidx::{self, ScanTable, Stats};
use mzlab_core::{budget_auto, early_scan, upload, Error};

use crate::early::Unindexed;
use crate::idx_progress::{Board, Rounds, Tally, READ, SCAN};
use crate::mapped::Mapped;
use crate::rpc::MapAt;

/// Threads of the build pool: `budget_auto::native_threads` (cores − 1 within the memory budget).
pub fn pool_size() -> usize {
    budget_auto::native_threads()
}

pub struct IdxBuilder {
    pub(crate) dir: PathBuf,
    pub(crate) pool: rayon::ThreadPool,
    /// name -> its stop flag: set by «Cancel», replaced by a new upload of the name (a stopped build keeps the flag it took)
    pub(crate) stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// how far each running build is (`idxprogress`)
    pub(crate) board: Board,
    /// name -> builds running or queued in `write` (so «Cancel» can say whether it stopped something)
    pub(crate) active: Mutex<HashMap<String, usize>>,
}

/// Counts a build of `name` in `IdxBuilder::active` while it lives.
pub(crate) struct ActiveBuild<'a>(&'a IdxBuilder, String);

impl<'a> ActiveBuild<'a> {
    pub(crate) fn new(b: &'a IdxBuilder, name: &str) -> Self {
        *b.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(name.to_string())
            .or_insert(0) += 1;
        ActiveBuild(b, name.to_string())
    }

    /// As `new`, but also clears `stop` under the same `active` lock `cancel` holds: a «Cancel» is either before the registration (and cleared with the old flag) or after it (and noted).
    pub(crate) fn begin(b: &'a IdxBuilder, name: &str, stop: &AtomicBool) -> Self {
        let mut g = b.active.lock().unwrap_or_else(|e| e.into_inner());
        stop.store(false, Ordering::Relaxed);
        *g.entry(name.to_string()).or_insert(0) += 1;
        ActiveBuild(b, name.to_string())
    }
}

impl Drop for ActiveBuild<'_> {
    fn drop(&mut self) {
        let mut g = self.0.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.get_mut(&self.1) {
            *c -= 1;
            if *c == 0 {
                g.remove(&self.1);
            }
        }
        if g.is_empty() {
            crate::heap_rest::soon();
        }
    }
}

/// The error of a build stopped by «Cancel»: the page then removes the file (`lr_remove`), as the site does.
pub(crate) fn cancelled() -> Error {
    Error::new("err.load.cancelled")
}

/// A file or source of a build that fails at its next read or write once the build is stopped.
pub(crate) struct Fermabile<'a, T> {
    inner: T,
    stop: &'a AtomicBool,
}

impl<'a, T> Fermabile<'a, T> {
    pub(crate) fn new(inner: T, stop: &'a AtomicBool) -> Self {
        Fermabile { inner, stop }
    }
    fn go(&self) -> std::io::Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("cancelled"));
        }
        Ok(())
    }
}

impl<T: Read> Read for Fermabile<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.go()?;
        self.inner.read(buf)
    }
}

impl<T: Write> Write for Fermabile<'_, T> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.go()?;
        self.inner.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl<T: Seek> Seek for Fermabile<'_, T> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

impl<T: ReadAt> ReadAt for Fermabile<'_, T> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.go().map_err(|_| cancelled())?;
        self.inner.read_at(off, buf)
    }
}

/// The body of `idx/build`: eight items, each as a little-endian `u32` length and the bytes: levels (u8), polarities (i8), RT (f64 LE), TIC (f64 LE),
/// the JSON rows of the scans, the `source` object, the `run` object (UTF-8), and one byte for `hr1`.
pub fn decode_inputs(body: &[u8]) -> Result<ScanTable, Error> {
    let bad = || Error::new("err.file.index").with("detail", "bad scan table");
    let mut at = 0usize;
    let mut items: Vec<&[u8]> = Vec::new();
    for _ in 0..8 {
        let head = body.get(at..at + 4).ok_or_else(bad)?;
        let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        at += 4;
        items.push(body.get(at..at + len).ok_or_else(bad)?);
        at += len;
    }
    let f64s = |b: &[u8]| -> Vec<f64> {
        b.chunks_exact(8)
            .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect()
    };
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).map_err(|_| bad());
    let table = ScanTable {
        level: items[0].to_vec(),
        polarity: items[1].iter().map(|&b| b as i8).collect(),
        rt: f64s(items[2]),
        tic: f64s(items[3]),
        scans_json: items[4].to_vec(),
        source_json: text(items[5])?,
        run_json: text(items[6])?,
        hr1: items[7].first().is_some_and(|&b| b != 0),
        declared: 0,
    };
    if table.polarity.len() != table.level.len()
        || table.rt.len() != table.level.len()
        || table.tic.len() != table.level.len()
    {
        return Err(bad());
    }
    Ok(table)
}

impl IdxBuilder {
    pub fn new(dir: PathBuf) -> Result<IdxBuilder, Error> {
        IdxBuilder::with_threads(dir, pool_size())
    }

    /// A builder with `threads` threads (tests and measurements; the app takes `pool_size`).
    pub fn with_threads(dir: PathBuf, threads: usize) -> Result<IdxBuilder, Error> {
        std::fs::create_dir_all(&dir).map_err(|e| io_error(&e))?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
            .map_err(|e| Error::new("err.file.index").with("detail", e))?;
        Ok(IdxBuilder {
            dir,
            pool,
            stops: Mutex::default(),
            active: Mutex::default(),
            board: Board::default(),
        })
    }

    fn stop_of(&self, name: &str) -> Arc<AtomicBool> {
        let mut g = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        g.entry(name.to_string()).or_default().clone()
    }

    /// The stop flag of `name` (set by `cancel`), for work that is not an index build.
    pub(crate) fn stop_flag(&self, name: &str) -> Arc<AtomicBool> {
        self.stop_of(name)
    }

    /// «Cancel» of the loading of `name`: its builds (the index and the one as centroids) stop now and the ones asked later fail, until `resume`.
    /// Returns whether a build of the name was running or queued, so the caller notes a cancel only when it stopped something.
    pub fn cancel(&self, name: &str) -> bool {
        let mut hit = false;
        // `active` stays locked from the flag to the read: a build that sees the flag cannot drop its entry in between (its `Drop` takes the same lock)
        let g = self.active.lock().unwrap_or_else(|e| e.into_inner());
        for n in [
            name.to_string(),
            format!("{name}.cen"),
            format!("{name}.msn"),
        ] {
            self.stop_of(&n).store(true, Ordering::Relaxed);
            hit |= g.contains_key(&n);
        }
        hit
    }

    /// `name` (every file with none) left the list: its builds, running or waiting for a thread, stop. They keep the flag they took, so a later
    /// build of the name starts with a fresh one. Returns whether a build was running or waiting.
    pub fn abandon(&self, name: Option<&str>) -> bool {
        // the order of `cancel`: `active`, then `stops`
        let active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let mut stops = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        let names: Vec<String> = match name {
            Some(n) => vec![n.to_string(), format!("{n}.cen"), format!("{n}.msn")],
            None => stops.keys().cloned().collect(),
        };
        let mut hit = false;
        for n in &names {
            if let Some(f) = stops.remove(n) {
                f.store(true, Ordering::Relaxed);
                hit |= active.contains_key(n);
            }
        }
        hit
    }

    /// A new upload of `name` (`lr_put`) builds afresh.
    pub fn resume(&self, name: &str) {
        let mut g = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        g.remove(name);
        g.remove(&format!("{name}.cen"));
        g.remove(&format!("{name}.msn"));
    }

    pub fn path(&self, name: &str) -> Result<PathBuf, Error> {
        Ok(self
            .dir
            .join(format!("{}.mzidx", names::stem(&self.dir, clean(name)?))))
    }

    /// The name of the mzML whose index file is `<stem>.mzidx` (`names.rs`).
    pub(crate) fn name_of(&self, stem: &str) -> String {
        names::full(&self.dir, stem)
    }

    /// `len` bytes of the index from `off`.
    pub fn read(&self, name: &str, off: u64, len: u64) -> Result<Vec<u8>, Error> {
        let mut f = File::open(self.path(name)?).map_err(|e| io_error(&e))?;
        let size = f.metadata().map_err(|e| io_error(&e))?.len();
        let len = len.min(size.saturating_sub(off)).min(64 << 20);
        let mut buf = Vec::new();
        buf.try_reserve_exact(len as usize)
            .map_err(|_| Error::memory_budget())?;
        buf.resize(len as usize, 0);
        f.seek(SeekFrom::Start(off)).map_err(|e| io_error(&e))?;
        f.read_exact(&mut buf).map_err(|e| io_error(&e))?;
        Ok(buf)
    }

    pub fn remove(&self, name: &str) {
        if let Ok(p) = self.path(name) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// The index of `name` and its index as centroids (`lr_remove`).
    pub fn remove_all(&self, name: &str) {
        self.remove(name);
        self.remove(&format!("{name}.cen"));
    }

    /// The answer of `idxprogress?name`: how far the running build of `name` is, `{}` when none runs.
    pub fn progress(&self, name: &str) -> String {
        self.board.json(name)
    }

    /// `(size)` of an index in the folder, if there is one.
    pub fn size(&self, name: &str) -> Option<u64> {
        std::fs::metadata(self.path(name).ok()?)
            .ok()
            .map(|m| m.len())
    }
}

/// On Windows a `:` makes a drive-relative path or an NTFS alternate stream (`a:b`); elsewhere it is an ordinary character of a file name.
pub(crate) fn colon_unsafe(name: &str) -> bool {
    cfg!(windows) && name.contains(':')
}

/// A name that is only a file name (the page never chooses a path).
pub(crate) fn clean(name: &str) -> Result<&str, Error> {
    if name.is_empty()
        || name.contains(['/', '\\'])
        || name == "."
        || name == ".."
        || name.contains('\0')
        || colon_unsafe(name)
    {
        return Err(Error::new("err.file.index").with("detail", "bad name"));
    }
    Ok(name)
}

pub(crate) fn io_error(e: &std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

impl IdxBuilder {
    /// Builds the index of `source` (an mzML of the disk) as `<name>.mzidx`; waits for a free thread of the pool when several files are being built.
    /// `table`: the scan table the page sent; `None` reads it here (`upload::prepare_parallelo`: the SHA-256 is taken on a second thread meanwhile).
    pub fn build(
        &self,
        source: &Path,
        name: &str,
        table: Option<&ScanTable>,
    ) -> Result<Stats, Error> {
        let entry = self.board.begin(name);
        let p = &*entry.p;
        self.write(name, |out, spill, stop| {
            let map = Arc::new(Mapped::open(source).map_err(|e| io_error(&e))?);
            let size = map.bytes().len() as u64;
            p.sized(size);
            let read_back = match table {
                Some(_) => None,
                None => Some(upload::prepare_parallelo(
                    &mut Fermabile::new(MapAt(map.clone()), stop),
                    // the hashing thread reads the file in order (`in_order`): the system reads ahead of it for the map too. The progress is its own: the
                    // table reads the list of offsets at the end of the file first and is done long before
                    Tally::new(
                        Fermabile::new(
                            crate::in_order::FileAt::open(source)
                                .map_err(|e| io_error(&e))?
                                .0,
                            stop,
                        ),
                        p,
                        SCAN,
                        size,
                    ),
                    size,
                    name,
                )?),
            };
            let table = table.unwrap_or_else(|| &read_back.as_ref().expect("read above").table);
            // the chart of the page while the scans are decoded: the TIC the scan table already holds
            let ms1 = table.level.contains(&1);
            let pick = |v: &[f64]| -> Vec<f64> {
                (v.iter()
                    .zip(&table.level)
                    .filter(|(_, l)| !ms1 || **l == 1)
                    .map(|(x, _)| *x))
                .collect()
            };
            if ms1 && table.scans_json.len() <= early_scan::mzml::MAX_TABLE {
                let _ = p.scans.set(Unindexed::new(source, size, &table.scans_json));
            }
            p.early(&pick(&table.rt), &pick(&table.tic));
            crate::early::pause();
            crate::ram::check_index(table)?;
            let built = mzidx::build_mzml_spill(
                table,
                Tally::new(
                    Fermabile::new(Cursor::new(map.bytes()), stop),
                    p,
                    READ,
                    size,
                ),
                out,
                budget_auto::native_index_budget(),
                Some(&mut Rounds::new(spill, p)),
            );
            map.check()?; // an index built from a file that shrank meanwhile is thrown away
            built
        })
    }

    /// Runs `f` on a thread of the pool with the index file (`<name>.mzidx.<n>.part`, renamed `<name>.mzidx` when `f` succeeds, removed when it fails)
    /// and the scratch file (`<name>.mzidx.<n>.sp.part`: the peaks past the budget wait there, so the scans are decoded once; always removed).
    /// Both fail once «Cancel» stops `name` (`stop`, for the sources `f` reads); a build stopped, even one that ended past the cancel, leaves no file.
    pub(crate) fn write(
        &self,
        name: &str,
        f: impl FnOnce(
                &mut Fermabile<&mut File>,
                &mut Fermabile<&mut File>,
                &Arc<AtomicBool>,
            ) -> Result<Stats, Error>
            + Send,
    ) -> Result<Stats, Error> {
        let _indexing = crate::conv_queue::Indexing::new();
        let _active = ActiveBuild::new(self, name);
        let dest = self.path(name)?;
        let stop = self.stop_of(name);
        let stopped = || stop.load(Ordering::Relaxed);
        // a suffix per build: two builds of one name must not truncate each other's files
        static BUILD_SEQ: AtomicU64 = AtomicU64::new(0);
        let n = BUILD_SEQ.fetch_add(1, Ordering::Relaxed);
        let part = dest.with_extension(format!("mzidx.{n}.part"));
        let sp = dest.with_extension(format!("mzidx.{n}.sp.part"));
        let r = self.pool.install(|| -> Result<Stats, Error> {
            if stopped() {
                return Err(cancelled()); // cancelled while it waited for a thread of the pool
            }
            let mut out = File::create(&part).map_err(|e| io_error(&e))?;
            let mut spill = File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&sp)
                .map_err(|e| io_error(&e))?;
            f(
                &mut Fermabile::new(&mut out, &stop),
                &mut Fermabile::new(&mut spill, &stop),
                &stop,
            )
        });
        let _ = std::fs::remove_file(&sp);
        let r = if stopped() { Err(cancelled()) } else { r };
        match r {
            Ok(st) => match std::fs::rename(&part, &dest) {
                Ok(()) => Ok(st),
                Err(e) => {
                    let _ = std::fs::remove_file(&part);
                    crate::job_signal::note_failure(); // the last step failed: the batch must not end silently
                    Err(io_error(&e))
                }
            },
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                if crate::job_signal::is_failure(&e) {
                    crate::job_signal::note_failure();
                }
                Err(e)
            }
        }
    }
}

#[path = "idxbuild_names.rs"]
mod names;

#[cfg(test)]
#[path = "idxbuild_tests.rs"]
mod tests;
