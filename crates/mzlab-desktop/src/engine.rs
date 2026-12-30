//! The files of the session by slot (the index `k` of the page) and the answers of the engine, with the same arithmetic and the same
//! rounding as `mzlab-wasm` (RT to 4 decimals, intensities to 1, m/z to 3) so that the page gets the numbers it gets from Python.

use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::{analysis, mzml, raw, Error};

use crate::mapped::Mapped;

/// Files a picked folder may hold (an Agilent `.D` holds a few dozen).
const FOLDER_FILES: usize = 10_000;

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

/// A file chosen by the user (system dialog or drop): the page only ever sees its number.
#[derive(Clone, Debug)]
pub struct Picked {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

/// How far the writing of an mzML has got (read by `rawprogress` while `nat2mzml` runs in another thread).
#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub read: AtomicU64,
    pub written: AtomicU64,
    /// Scans converted and scans in the file (0 until the container is open).
    pub scans: AtomicU64,
    pub scans_total: AtomicU64,
}

/// A writer that counts the bytes written.
pub(crate) struct CountWrite<W: Write> {
    pub(crate) inner: W,
    pub(crate) progress: Arc<Progress>,
    /// Set by «Cancel»: the next write fails.
    pub(crate) stop: Option<Arc<std::sync::atomic::AtomicBool>>,
}
impl<W: Write> Write for CountWrite<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self
            .stop
            .as_ref()
            .is_some_and(|s| s.load(Ordering::Relaxed))
        {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.inner.write(buf)?;
        self.progress.written.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[derive(Default)]
pub(crate) struct Inner {
    /// progress of the conversion of each `.raw` (by the number of the picked file)
    pub(crate) progress: HashMap<u32, Arc<Progress>>,
    pub(crate) next_id: u32,
    pub(crate) picked: HashMap<u32, Picked>,
    runs: HashMap<u32, mzml::Run>,
    /// mzML files written by `nat2mzml` (also in `picked`, so that the page reads and opens them as any file); removed at exit.
    pub(crate) temps: Vec<PathBuf>,
}

/// Shared by the protocol handler (any thread) and the Tauri commands.
#[derive(Default)]
pub struct State {
    inner: Mutex<Inner>,
    /// the folder of the spectral libraries (`libraries.rs`)
    pub libs: crate::libraries::Folder,
    /// where the `.mzidx` of the picked files are built (`set_index_folder`; a folder of the system temp dir until then)
    idx: Mutex<Option<Arc<crate::idxbuild::IdxBuilder>>>,
    /// the indexes by slot, the methods: the operations of `rpc.rs`
    pub(crate) eng: Mutex<crate::rpc::Eng>,
    /// the files and the notebook of the student between two runs (`store.rs`)
    pub(crate) store: Mutex<crate::store::Store>,
    /// what the steps of mzFinder leave between two calls (`feat.rs`): the `.mzfeatf`, the table, the hypotheses
    pub(crate) feat: Mutex<crate::feat::FeatState>,
    /// `(done, total)` of the running `feat/align` (`feat_progress.rs`)
    pub(crate) feat_at: Mutex<(usize, usize)>,
    /// whether an alignment owns `feat_at` now (a later detection must not show its last fraction)
    pub(crate) feat_align: std::sync::atomic::AtomicBool,
    /// the background conversion of the maker's files to mzML (`conv_queue.rs`)
    pub(crate) queue: crate::conv_queue::Queue,
    /// the indexes built ahead for the files of the pointed folder, waiting for their file to be opened (`rpc_warm.rs`)
    pub(crate) warm: Mutex<std::collections::HashMap<String, crate::rpc_warm::Warm>>,
    /// the reader of the first window on a maker's file, before its index (`early.rs`)
    pub(crate) early: crate::early::Early,
    /// where the Flow keeps its `in`, `out` and `probe` folders (`set_flow_folder`; `mzlab-flow` in the system temp dir until then)
    pub(crate) flow_dir: Mutex<Option<std::path::PathBuf>>,
    pub(crate) reports: Mutex<crate::flow_progress::Reports>,
    /// the peptide search that runs (`rpc_pepsearch.rs`)
    pub(crate) peptides: crate::rpc_pepsearch::Board,
    /// the files of the last protein study (`rpc_proteins.rs`)
    pub(crate) exports: crate::rpc_proteins::Exports,
}

pub type Result<T> = std::result::Result<T, Error>;

impl State {
    pub fn new() -> State {
        State::default()
    }

    /// Moves the folders of the Flow runs to `dir`, so that processes sharing the system temp dir (parallel test binaries) do not overwrite each other's outputs.
    pub fn set_flow_folder(&self, dir: PathBuf) {
        *self.flow_dir.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
    }

    /// The root of the Flow folders: the one set by `set_flow_folder`, else `mzlab-flow` in the system temp dir.
    pub(crate) fn flow_root(&self) -> PathBuf {
        let set = self
            .flow_dir
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        set.unwrap_or_else(|| std::env::temp_dir().join("mzlab-flow"))
    }

    /// The cache folder of the app for the indexes (the page asks for the builder through `idx/...`).
    pub fn set_index_folder(&self, dir: PathBuf) -> Result<()> {
        let b = crate::idxbuild::IdxBuilder::new(dir)?;
        *self.idx.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(b));
        Ok(())
    }

    /// `set_index_folder` with a pool of `threads` threads (tests and measurements: the bytes of the indexes do not depend on it).
    pub fn set_index_folder_threads(&self, dir: PathBuf, threads: usize) -> Result<()> {
        let b = crate::idxbuild::IdxBuilder::with_threads(dir, threads)?;
        *self.idx.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(b));
        Ok(())
    }

    /// The folder of the app for what survives a run: the list of the files, the notebook, the files made by the app.
    pub fn set_data_folder(&self, dir: PathBuf) {
        self.store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_dir(dir);
    }

    pub fn indexer(&self) -> Result<Arc<crate::idxbuild::IdxBuilder>> {
        let mut g = self.idx.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            *g = Some(Arc::new(crate::idxbuild::IdxBuilder::new(
                std::env::temp_dir().join("mzlab-mzidx"),
            )?));
        }
        Ok(g.as_ref().cloned().expect("just set"))
    }

    /// `idx/build`: the index of the picked file `id`, built in the cache folder as `<name>.mzidx`. Returns the statistics as JSON.
    pub fn build_index(&self, id: u32, name: &str, body: &[u8]) -> Result<String> {
        let p = self.picked(id)?;
        let table = crate::idxbuild::decode_inputs(body)?;
        let st = self.indexer()?.build(&p.path, name, Some(&table))?;
        Ok(format!(
            "{{\"scans\":{},\"peaks\":{},\"sections\":{},\"passes\":{},\"size\":{},\"missing\":{}}}",
            st.scans, st.peaks, st.sections, st.passes, st.bytes, st.missing
        ))
    }

    pub(crate) fn lock_inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.lock()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Registers a file of the disk and returns its number.
    pub fn pick(&self, path: PathBuf) -> Result<(u32, Picked)> {
        let meta = std::fs::metadata(&path).map_err(|e| io_error(&e))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut g = self.lock();
        g.next_id += 1;
        let id = g.next_id;
        let p = Picked {
            path,
            name,
            size: meta.len(),
        };
        g.picked.insert(id, p.clone());
        Ok((id, p))
    }

    /// Registers every file under the folder `dir` (a dataset folder such as an Agilent `.D`), in name order, each named by its path from the
    /// folder's parent with `/` (`x.D/AcqData/MSScan.bin`, the names `flow_set` and the site's `webkitRelativePath` give). Returns `(number, name, size)`.
    /// More than `FOLDER_FILES` files is `err.file.folder` (a folder picked by mistake is not walked to the end).
    pub fn pick_folder(&self, dir: &std::path::Path) -> Result<Vec<(u32, String, u64)>> {
        fn walk(d: &std::path::Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
            let mut e: Vec<PathBuf> = std::fs::read_dir(d)
                .map_err(|e| io_error(&e))?
                .flatten()
                .map(|e| e.path())
                .collect();
            e.sort();
            for p in e {
                let n = format!(
                    "{prefix}/{}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                );
                if p.is_dir() {
                    walk(&p, &n, out)?;
                } else {
                    out.push((n, p));
                }
                if out.len() > FOLDER_FILES {
                    return Err(Error::new("err.file.folder").with("max", FOLDER_FILES));
                }
            }
            Ok(())
        }
        let top = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut found = Vec::new();
        walk(dir, &top, &mut found)?;
        found
            .into_iter()
            .map(|(name, path)| {
                let (id, p) = self.pick(path)?;
                Ok((id, name, p.size))
            })
            .collect()
    }

    pub(crate) fn picked(&self, id: u32) -> Result<Picked> {
        self.lock()
            .picked
            .get(&id)
            .cloned()
            .ok_or_else(|| Error::new("err.file.unknown").with("detail", "unknown file"))
    }

    /// Opens an mzML of the disk in `slot`. Returns the summary JSON that `mzlab-wasm` gives:
    /// `{"spectra": n, "levels": {"1": [scans, profile scans], ...}, "unit": bool, "chromatograms": m}`.
    pub fn open(&self, slot: u32, id: u32) -> Result<String> {
        let p = self.picked(id)?;
        let map = Mapped::open(&p.path).map_err(|e| io_error(&e))?;
        let run = if is_raw(&p.name) {
            raw::read(Cursor::new(map.bytes()))
        } else {
            mzml::read(Cursor::new(map.bytes()))
        };
        map.check()?; // a file that shrank while it was parsed: that error first, not the parser's
        let run = run?;
        let mut levels: BTreeMap<u8, (usize, usize)> = BTreeMap::new();
        for s in &run.spectra {
            let e = levels.entry(s.level).or_default();
            e.0 += 1;
            e.1 += s.profile as usize;
        }
        let lv: Vec<String> = levels
            .iter()
            .map(|(l, (n, p))| format!("\"{l}\":[{n},{p}]"))
            .collect();
        let out = format!(
            "{{\"spectra\":{},\"levels\":{{{}}},\"unit\":{},\"chromatograms\":{}}}",
            run.spectra.len(),
            lv.join(","),
            analysis::is_unit_resolution(&run.analyzers, &run.spectra),
            run.chromatograms.len()
        );
        self.lock().runs.insert(slot, run);
        Ok(out)
    }

    pub fn close(&self, slot: u32) {
        self.lock().runs.remove(&slot);
    }

    pub fn reset(&self) {
        self.lock().runs.clear();
    }

    /// `(total, read, written, scans, scans_total)` of the conversion of the `.raw` with this number: bytes of the file, bytes read,
    /// bytes of the mzML written, scans converted and scans in the file (None if it never started).
    pub fn raw_progress(&self, id: u32) -> Option<(u64, u64, u64, u64, u64)> {
        self.lock().progress.get(&id).map(|p| {
            (
                p.total.load(Ordering::Relaxed),
                p.read.load(Ordering::Relaxed),
                p.written.load(Ordering::Relaxed),
                p.scans.load(Ordering::Relaxed),
                p.scans_total.load(Ordering::Relaxed),
            )
        })
    }

    /// Copies a converted mzML (or any picked file) to `dest`, which may be the file itself (`conv_save::replace_with_copy`); returns the size.
    pub fn save_copy(&self, id: u32, dest: &std::path::Path) -> Result<u64> {
        let p = self.picked(id)?;
        crate::conv_save::replace_with_copy(&p.path, dest).map_err(|e| io_error(&e))
    }

    /// The number of the file with this name and size (the page knows files by name and size only), the newest first.
    pub fn find(&self, name: &str, size: u64) -> Option<u32> {
        let g = self.lock();
        g.picked
            .iter()
            .filter(|(_, p)| p.name == name && p.size == size)
            .map(|(id, _)| *id)
            .max()
    }

    /// The state of the running app: `new`, after removing the temporary mzML files that a crashed or killed earlier run left in the temp folder
    /// (untouched for a day), because the exit cleanup of that run never ran.
    pub fn for_app() -> State {
        crate::temp_mzml::sweep_stale(
            &std::env::temp_dir(),
            std::process::id(),
            std::time::Duration::from_secs(86_400),
        );
        State::new()
    }

    /// Removes the temporary mzML files (at exit).
    pub fn cleanup(&self) {
        for p in self.lock().temps.drain(..) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// `len` bytes from `off` of a file picked by the user or written by `nat2mzml`.
    pub fn chunk(&self, id: u32, off: u64, len: u64) -> Result<Vec<u8>> {
        let map = Mapped::open(&self.picked(id)?.path).map_err(|e| io_error(&e))?;
        let b = map.bytes();
        let a = (off as usize).min(b.len());
        let z = (off.saturating_add(len) as usize).min(b.len());
        let out = b[a..z].to_vec();
        map.check()?;
        Ok(out)
    }

    fn with_run<T>(&self, slot: u32, f: impl FnOnce(&mzml::Run) -> T) -> Result<T> {
        let g = self.lock();
        g.runs
            .get(&slot)
            .map(f)
            .ok_or_else(|| Error::new("err.file.raw").with("detail", "slot not open"))
    }

    /// `[rt(n), y(n)]` of the TIC of one level (`px > 0`: at most two points per pixel column).
    pub fn tic(&self, slot: u32, level: u8, px: u32) -> Result<Vec<f64>> {
        self.with_run(slot, |r| {
            let (rt, y) = analysis::tic(&r.spectra, level);
            trace(&rt, &y, px)
        })
    }

    /// `[rt(n), y(n)]` of the XIC over `mz ± tol`.
    pub fn xic(&self, slot: u32, level: u8, mz: f64, tol: f64, px: u32) -> Result<Vec<f64>> {
        self.with_run(slot, |r| {
            let (rt, y) = analysis::xic(&r.spectra, level, mz - tol, mz + tol);
            trace(&rt, &y, px)
        })
    }

    /// Centroid scans `i0..=i1` of one level in bins of `bin_da`: `[n_total, count, (sid, rt, k, mz(k), y(k)) per scan]`;
    /// empty if `i0` is out of range.
    pub fn spectra(&self, slot: u32, level: u8, i0: u32, i1: u32, bin_da: f64) -> Result<Vec<f64>> {
        self.with_run(slot, |r| {
            let all: Vec<&mzml::Spectrum> = r.spectra.iter().filter(|s| s.level == level).collect();
            if i0 as usize >= all.len() {
                return Vec::new();
            }
            let mut out = vec![all.len() as f64, 0.0];
            let mut count = 0.0;
            for (pos, s) in all.iter().enumerate() {
                if (pos as u32) < i0 || pos as u32 > i1 {
                    continue;
                }
                let (mz, y) = if s.mz.is_empty() {
                    (Vec::new(), Vec::new())
                } else {
                    analysis::bin_centroids(&s.mz, &s.intensity, bin_da)
                };
                // the AUTO rule of `/api/spectra`: unit-resolution centroids are merged per nominal mass
                let (mz, y) = mzlab_core::specpeaks::merge_unit(&mz, &y);
                out.push(s.index as f64);
                out.push(r4(s.rt));
                out.push(mz.len() as f64);
                out.extend(mz.iter().map(|v| r3(*v)));
                out.extend(y.iter().map(|v| r1(*v)));
                count += 1.0;
            }
            out[1] = count;
            out
        })
    }
}

fn trace(rt: &[f64], y: &[f64], px: u32) -> Vec<f64> {
    let keep = analysis::minmax_indices(rt, y, px as usize);
    let n = keep.len();
    let mut out = vec![0.0; 2 * n];
    for (j, &i) in keep.iter().enumerate() {
        out[j] = r4(rt[i]);
        out[n + j] = r1(y[i]);
    }
    out
}

fn is_raw(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".raw")
}

fn io_error(e: &std::io::Error) -> Error {
    Error::new("err.file.raw").with("detail", e.to_string())
}
