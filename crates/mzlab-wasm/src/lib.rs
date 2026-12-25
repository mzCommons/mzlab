//! wasm-bindgen bridge. It runs only inside a Web Worker; the main thread gets ready-to-draw arrays.
//!
//! Every answer is written into a `Float64Array` the caller provides (the worker recycles them, so no allocation per frame):
//! `[rt(n), y(n)]` for chromatograms and `[n_total, count, (sid, rt, k, mz(k), y(k)) per scan]` for spectra. Errors are JSON
//! `{"error_key": ..., "params": {...}}` strings (the page translates the key), never a text.
#![forbid(unsafe_code)]
mod xicbin; mod labels; mod background_cr; mod info; mod diff; mod items; mod method; mod budget_js;
use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::ReadAt;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{analysis, budget::MemBudget, mzidx, mzml};
pub(crate) use mzlab_core::coalesce::Accorpa;
use std::collections::HashMap;
use std::io::Write;
use wasm_bindgen::prelude::*;
mod scans;
mod cache;
mod centroids; mod panic; mod adduct;
pub mod external;
mod counted;
mod zip;
mod natives; mod natives_samples; mod fingerprints;
mod courier;
mod streamed;
mod natives_engine;
mod natives_xic;
mod source_check;
mod blocks;
mod gunzip;
mod peak_area;
mod parent_ms2;
mod first_mzml;
pub use peak_area::{blank_ratio, noise_floor, peak_area, window_end};
pub(crate) use blocks::{js_blocks, BLOCK};

/// Version of the engine (core crate), for the page to show and to check the loaded .wasm.
#[wasm_bindgen]
pub fn version() -> String {
    mzlab_core::version().to_string()
}

/// Sends what is written to JS in blocks: `sink(Uint8Array)`; the page keeps the pieces as Blob parts (outside the WASM memory).
pub(crate) struct BlockWriter {
    pub(crate) sink: Function,
    pub(crate) buf: Vec<u8>,
}

impl BlockWriter {
    fn flush_block(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let a = Uint8Array::from(&self.buf[..]);
        self.sink
            .call1(&JsValue::NULL, &a)
            .map_err(|_| std::io::Error::other("sink failed"))?;
        self.buf.clear();
        Ok(())
    }
}

impl Write for BlockWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= BLOCK {
            self.flush_block()?;
        }
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.flush_block()
    }
}

/// The error as the JSON text the page parses.
fn error_text(e: &mzlab_core::Error) -> String {
    e.to_json()
}

pub(crate) fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&error_text(e))
}

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

/// The files opened in the worker, by slot (the index `k` of the session).
#[wasm_bindgen]
#[derive(Default)]
pub struct Engine {
    runs: HashMap<u32, mzml::Run>,
    /// The `.mzidx` of each file: the routes that need only the index are answered from it (no mzML is read).
    pub(crate) idx: HashMap<u32, Routes<JsReader>>,
    /// Bytes the cache (maps, arrays and blocks of the indexes) may hold (`set_budget_mb`; 0 = the default).
    pub(crate) cache_cap: usize, pub(crate) work_cap: usize,    // work_cap: what the files opened whole may hold together
    /// The slots read straight from the files of a maker (`natives.rs`).
    pub(crate) nat: natives::Natives,
}

/// Bytes of the index file asked to JS: `read(offset, length) -> Uint8Array`.
pub(crate) struct JsReader {
    pub(crate) read: Function,
}

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        // a read of the file the page holds: the index reads turn it into `error.badIndex` themselves (`idxread::index_bytes`)
        let len = buf.len();
        let bad = || mzlab_core::idxread::read_error(off, len);
        let v = self
            .read
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| bad())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| bad())?;
        if a.length() as usize != buf.len() {
            return Err(bad());
        }
        a.copy_to(buf);
        Ok(())
    }
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine::default()
    }

    /// Opens a file of `size` bytes read through `read(offset, length)`. Returns a JSON summary
    /// `{"spectra": n, "levels": {"1": [scans, profile scans], ...}, "unit": bool, "chromatograms": m}`.
    pub fn open(&mut self, slot: u32, size: f64, read: Function) -> Result<String, JsValue> {
        self.runs.remove(&slot);
        let mut run = mzml::read(js_blocks(read, size as u64)).map_err(|e| error_json(&e))?;
        self.fits_work(&run)?;
        // No `Engine::runs` route reads the 64-bit intensities (tic/xic/spectra use the f32 `intensity`): drop them.
        for s in &mut run.spectra {
            s.wide = None;
        }
        let mut levels: std::collections::BTreeMap<u8, (usize, usize)> = Default::default();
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
        self.runs.insert(slot, run);
        Ok(out)
    }

    pub fn close(&mut self, slot: u32) {
        self.runs.remove(&slot);
        self.idx.remove(&slot);
        self.nat.forget(slot);
    }

    pub fn close_all(&mut self) {
        self.runs.clear();
        self.idx.clear();
        self.nat.clear();
    }

    /// Opens the `.mzidx` of a file (`size` bytes, read through `read(offset, length)`). Returns `{"scans": n, "hr1": bool}`.
    pub fn open_index(&mut self, slot: u32, size: f64, read: Function) -> Result<String, JsValue> {
        // beside the files already open: their cache goes first, then the refusal names them (routes_open.rs, the same as the desktop `idxopen`)
        mzlab_core::routes_open::open_slot(&mut self.idx, slot, None, || Ok((JsReader { read: read.clone() }, size as u64))).map_err(|e| error_json(&e))
    }

    /// `slot` over the index already open in `from` (the same `.mzidx`, read through `read`): the slots of one file share its scan table instead of
    /// parsing it again (`Index::over`). "" when `from` holds none: the caller opens it with `open_index`.
    pub fn share_index(&mut self, slot: u32, from: u32, read: Function) -> String {
        if slot == from || !self.idx.contains_key(&from) {
            return String::new();
        }
        mzlab_core::routes_open::open_slot(&mut self.idx, slot, Some(from), || Ok((JsReader { read: read.clone() }, 0))).unwrap_or_default()
    }

    /// Makes the item at `slot` the polarity part of a mixed file (`1` or `-1`; anything else = the whole file).
    pub fn set_polarity(&mut self, slot: u32, pol: i32) { if let Some(r) = self.idx.get_mut(&slot) { r.pol = [1, -1].contains(&pol).then_some(pol as i8); } }

    /// Makes the item at `slot`, just opened, the experiment `tag` of a mixed file (`file#tag`): `Index::keep_part`.
    pub fn set_part(&mut self, slot: u32, tag: &str) { if let Some(r) = self.idx.get_mut(&slot) { r.idx.keep_part(tag); } }

    /// The answer of an `api/...` route that only needs the index, as JSON text; an empty string = not answered here (Python's).
    pub fn route(&mut self, slot: u32, path: &str, query: &str) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Ok(String::new());
        };
        r.handle(path, &Query::parse(query))
            .map(|a| a.unwrap_or_default())
            .map_err(|e| error_json(&e))
    }

    /// `/api/scaninfo` of scan `sid`: the scan comes from the index, the header from the mzML (`size` bytes, read through `read`). Empty = Python's.
    pub fn scaninfo(
        &mut self,
        slot: u32,
        sid: u32,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        match self.idx.get(&slot) {
            Some(r) if r.has_scans() => r
                .scaninfo(sid as usize, &mut self.nat.src(slot, read, size)?.0)
                .map_err(|e| error_json(&e)),
            _ => Ok(String::new()),
        }
    }

    /// `/api/spectrum` the index alone did not answer, with the mzML (`read`): ONE scan of a centroid HR file (its exact peaks) or a profile level of
    /// single-precision peaks (its spacing read from the mzML first). Empty = Python's.
    pub fn spectrum_exact(&mut self, slot: u32, query: &str, read: Function) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else { return Ok(String::new()) };
        r.mzml_route("/api/spectrum", &Query::parse(query), &mut self.nat.src(slot, read, 0.0)?.0).map(|a| a.unwrap_or_default()).map_err(|e| error_json(&e))
    }

    /// The SRM transitions of the file at `slot` (`[{id, q1, q3, ce, name, dwell, rt, y}]`), from the chromatograms of its mzML (`api/mrm`).
    pub fn mrm(&mut self, slot: u32, size: f64, read: Function) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        };
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        mzlab_core::fileroutes::mrm_transitions(&mut m, &chroms).map_err(|e| error_json(&e))
    }

    /// The entry of the loading table for the file at `slot` (index opened with `open_index`; the mzML is read through `read`): JSON, `App.files()` of Python.
    pub fn lr_entry(
        &mut self,
        slot: u32,
        name: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        };
        let mut m = self.nat.mzml(slot, read, size)?;
        mzlab_core::lr::file_entry(&mut r.idx, &mut m, name, size as u64)
            .map_err(|e| error_json(&e))
    }

    /// The session items of the file at `slot` for a sample (`{label, type, time, conc, cunit, rep, sha256}` as JSON, `{}` = guessed from the name):
    /// `[{"info": Item.info(), "hr": bool}]`, one item per part of a mixed file.
    pub fn lr_items(
        &mut self,
        slot: u32,
        name: &str,
        size: f64,
        read: Function,
        sample: &str,
    ) -> Result<String, JsValue> {
        use mzlab_core::json::{self, Value};
        let Some(r) = self.idx.get_mut(&slot) else {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        };
        let v = json::parse(sample.as_bytes()).map_err(|e| error_json(&e))?;
        let s = |k: &str| v.get(k).and_then(Value::str).map(String::from);
        let sample = mzlab_core::lr::Sample {
            label: s("label"),
            typ: s("type"),
            time: v.get("time").and_then(Value::f64),
            conc: v.get("conc").and_then(Value::f64),
            cunit: s("cunit"),
            rep: s("rep"),
            sha256: s("sha256"),
        };
        let mut m = self.nat.mzml(slot, read, size)?;
        let items = mzlab_core::lr::open_items(&mut r.idx, &mut m, name, &sample)
            .map_err(|e| error_json(&e))?;
        let body: Vec<String> = items
            .iter()
            .map(|i| format!("{{\"info\":{},\"hr\":{}}}", i.info, i.hr))
            .collect();
        Ok(format!("[{}]", body.join(",")))
    }

    /// `{"rt": [...], "y": [...]}` of the XIC of one level from the index.
    pub fn index_xic(
        &mut self,
        slot: u32,
        level: u8,
        mz: f64,
        tol: f64,
    ) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Ok(String::new());
        };
        r.xic(mz, tol, level).map_err(|e| error_json(&e))
    }

    /// Number of scans of one level (the capacity a trace needs); `u32::MAX` when no run is open at `slot` (the worker answers `err.file.raw`, as the desktop engine).
    pub fn count(&self, slot: u32, level: u8) -> u32 {
        self.runs.get(&slot).map_or(u32::MAX, |r| {
            r.spectra.iter().filter(|s| s.level == level).count() as u32
        })
    }

    /// TIC of one level into `out` as `[rt(n), y(n)]` (RT rounded to 4 decimals, y to 1, as the page gets them from Python);
    /// `px > 0` keeps at most two points per pixel column. Returns n (0 if the slot or `out` does not fit).
    pub fn tic(&self, slot: u32, level: u8, px: u32, out: &mut [f64]) -> u32 {
        match self.runs.get(&slot) {
            Some(r) => {
                let (rt, y) = analysis::tic(&r.spectra, level);
                write_trace(&rt, &y, px, out)
            }
            None => 0,
        }
    }

    /// XIC over `mz ± tol` of one level, same layout as `tic`.
    pub fn xic(&self, slot: u32, level: u8, mz: f64, tol: f64, px: u32, out: &mut [f64]) -> u32 {
        match self.runs.get(&slot) {
            Some(r) => {
                let (rt, y) = analysis::xic(&r.spectra, level, mz - tol, mz + tol);
                write_trace(&rt, &y, px, out)
            }
            None => 0,
        }
    }

    /// Length of the array `spectra` needs for the scans `i0..=i1` of one level (0 if out of range, `u32::MAX` when no run is open at `slot`).
    pub fn spectra_len(&self, slot: u32, level: u8, i0: u32, i1: u32) -> u32 {
        let Some(r) = self.runs.get(&slot) else {
            return u32::MAX;
        };
        let mut len = 2usize;
        let mut pos = 0u32;
        for s in r.spectra.iter().filter(|s| s.level == level) {
            if pos >= i0 && pos <= i1 {
                len += 3 + 2 * s.mz.len();
            }
            pos += 1;
        }
        if i0 >= pos {
            0
        } else {
            len as u32
        }
    }

    /// Centroid scans `i0..=i1` of one level in bins of `bin_da` (unit resolution), into `out`:
    /// `[n_total, count, (sid, rt, k, mz(k), y(k)) per scan]`, m/z rounded to 3 decimals and y to 1 as Python does.
    /// Returns the length written (0 if out of range or `out` too short).
    pub fn spectra(
        &self,
        slot: u32,
        level: u8,
        i0: u32,
        i1: u32,
        bin_da: f64,
        out: &mut [f64],
    ) -> u32 {
        let Some(r) = self.runs.get(&slot) else {
            return 0;
        };
        let total = r.spectra.iter().filter(|s| s.level == level).count();
        if i0 as usize >= total || out.len() < 2 {
            return 0;
        }
        let mut w = 2usize;
        let mut count = 0.0;
        for (pos, s) in r.spectra.iter().filter(|s| s.level == level).enumerate() {
            if (pos as u32) < i0 || pos as u32 > i1 {
                continue;
            }
            let (mz, y) = if s.mz.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                analysis::bin_centroids(&s.mz, &s.intensity, bin_da)
            };
            // unit-resolution centroids are merged per nominal mass (the AUTO rule of `/api/spectra`); `merge=0` is Python's (rust-bridge.js)
            let (mz, y) = mzlab_core::specpeaks::merge_unit(&mz, &y);
            if w + 3 + 2 * mz.len() > out.len() {
                return 0;
            }
            out[w] = s.index as f64;
            out[w + 1] = r4(s.rt);
            out[w + 2] = mz.len() as f64;
            w += 3;
            for (i, v) in mz.iter().enumerate() {
                out[w + i] = r3(*v);
            }
            w += mz.len();
            for (i, v) in y.iter().enumerate() {
                out[w + i] = r1(*v);
            }
            w += y.len();
            count += 1.0;
        }
        out[0] = total as f64;
        out[1] = count;
        w as u32
    }

    /// Test hook: aborts the instance like a lost memory or a panic would (the worker supervisor must recover).
    pub fn crash(&self) {
        #[cfg(target_arch = "wasm32")]
        core::arch::wasm32::unreachable();
        #[cfg(not(target_arch = "wasm32"))]
        panic!("crash hook");
    }
}

fn f64s(b: &[u8]) -> Vec<f64> {
    b.chunks_exact(8)
        .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
        .collect()
}

/// The files of the session as the page describes them: `[{slot, label, time, full}]`, in session order.
pub(crate) fn session_items(items: &str) -> Result<Vec<mzlab_core::originroute::ItemMeta>, JsValue> {
    mzlab_core::originroute::session_items(items).map_err(|e| error_json(&e))
}

/// The routes over the files of the session (evidence of origin, maps).
#[wasm_bindgen]
impl Engine {
    /// `api/origin` over the session `items` for the item `k`; `query` = `mz`, `parent`, `rt0`, `rt1`, `formula`.
    /// Empty = Python's (a file without index).
    pub fn origin(&mut self, items: &str, k: i32, query: &str) -> Result<String, JsValue> {
        use mzlab_core::originroute::{origin_route, Ask};
        let metas = session_items(items)?;
        let q = Query::parse(query);
        let num = |n: &str| q.num(n).map_err(|e| error_json(&e));
        let (Some(mz), Some(parent)) = (num("mz")?, num("parent")?) else {
            return Ok(String::new());
        };
        let ask = Ask { k: k as i64, mz, parent, rt0: num("rt0")?, rt1: num("rt1")?, formula: q.some("formula") };
        match origin_route(&metas, &mut self.idx, &ask).map_err(|e| error_json(&e))? {
            Some(rep) => Ok(mzlab_core::jsonb::write(&rep)),
            None => Ok(String::new()),
        }
    }

    /// `api/subxic` of the high-resolution survey in `slot` (the item `k` of the session): empty = Python's (not high resolution, a request Python refuses).
    pub fn subxic(&mut self, slot: u32, k: i32, query: &str) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else { return Ok(String::new()) };
        let out = mzlab_core::subxic::subxic(r, k as i64, &Query::parse(query)).map_err(|e| error_json(&e))?;
        Ok(out.unwrap_or_default())
    }
}

/// Builds the `.mzidx` of an mzML of `size` bytes (read through `read(offset, length)`, decoded again for every pass) and writes it with
/// `write(offset, bytes)`. The scan table (levels, polarities as signed bytes, RT and TIC as little-endian `f64`, the JSON rows,
/// the `source` and `run` objects) comes from the Python reader. `budget_mb` bounds the peaks held in memory, `cap_mb` is the budget of the instance (0 = 192), checked before the copies of the table (`error.memoryBudget`, phase `index`); `aiuti` ({send, take, window} or undefined) gives the arrays to helper workers (`courier.rs`), same bytes. Returns the statistics as JSON;
/// errors are JSON with a key (`error.memoryBudget` when memory cannot be reserved).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn build_mzidx(
    size: f64,
    read: Function,
    write: Function,
    levels: &[u8],
    polarities: &[u8],
    rt: &[u8],
    tic: &[u8],
    scans_json: Vec<u8>,
    source_json: String,
    run_json: String,
    hr1: bool,
    budget_mb: u32,
    spill_put: Option<Function>,
    spill_get: Option<Function>,
    cap_mb: f64,
    aiuti: JsValue,
) -> Result<String, JsValue> {
    mzlab_core::estimate::check_index(&MemBudget::from_request(cap_mb), levels.len(), scans_json.len(), (budget_mb as usize) << 20).map_err(|e| error_json(&e))?;
    let table = mzidx::ScanTable {
        level: levels.to_vec(),
        polarity: polarities.iter().map(|&b| b as i8).collect(),
        rt: f64s(rt),
        tic: f64s(tic),
        scans_json,
        source_json,
        run_json,
        hr1,
        declared: 0,
    };
    // every call of `write` is an OPFS write and a read-back in the worker: contiguous writes go in blocks of 1 MiB (`accorpa`), same bytes
    let mut out = Accorpa::flussi(natives::JsOutput { write });
    // peaks that do not fit in the budget go to a scratch file (a second file of OPFS) instead of being decoded again by every round
    let mut spill = spill_put.zip(spill_get).map(|(put, get)| Accorpa::new(natives::JsSpill { put, get, rounds: courier::JsCorriere::rounds(&aiuti) }));
    let st = mzidx::build_mzml_corriere(
        &table,
        js_blocks(read, size as u64),
        &mut out,
        (budget_mb as usize) << 20,
        spill.as_mut().map(|s| s as &mut dyn mzlab_core::mzidx_spill::Spill),
        &mut courier::JsCorriere::new(&aiuti),
    ).map_err(|e| error_json(&e))?;
    out.fine().map_err(|e| error_json(&e))?;
    Ok(format!(
        "{{\"scans\":{},\"peaks\":{},\"sections\":{},\"passes\":{},\"bytes\":{},\"damaged\":{},\"damaged_traces\":{},\"rewidth\":{}}}",
        st.scans, st.peaks, st.sections, st.passes, st.bytes, st.damaged, st.damaged_traces, st.rewidth
    ))
}

/// `/api/provenance`: the first line and the rows of the provenance of an exported table (`mzlab-core::provenance`, schema `provenance/1`).
#[wasm_bindgen]
pub fn provenance(ctx: &str) -> String {
    mzlab_core::provenance::build(ctx)
}

/// `/api/elements`: the periodic table for MS (`elements/1`, `mzlab-core::periodic`).
#[wasm_bindgen]
pub fn elements() -> String {
    mzlab_core::periodic::elements_json()
}

/// `/api/formula`: neutral mass and ion m/z of a formula (`mzlab-core::elements`); an error is JSON with a key.
#[wasm_bindgen]
pub fn formula_mz(formula: &str, adduct: &str) -> Result<String, JsValue> {
    mzlab_core::elements::formula_mz_ext(formula, if adduct.is_empty() { None } else { Some(adduct) }).map_err(|e| error_json(&e))
}

/// `api/isotope_fine` from its query string (`?n=C:13,H:25&z=1&min=0.1`): the fine isotope structure of one ion as JSON; an error is JSON with a key.
#[wasm_bindgen]
pub fn isotope_fine(query: &str) -> Result<String, JsValue> {
    mzlab_core::isofine::isotope_fine_route(query).map_err(|e| error_json(&e))
}

/// `api/composition` from its query string (`?mz=...&elements=...`): the JSON of the formulas that fit, or empty when Python must answer.
#[wasm_bindgen]
pub fn composition(query: &str) -> String {
    mzlab_core::comproute::composition_route(&Query::parse(query)).unwrap_or_default()
}

/// What the index builder and the loading table need of an uploaded mzML, without Python (`mzlab-core::upload`): the scan table as the eight inputs of
/// `build_mzidx` (levels, polarities, rt, tic, rows, source, run, hr1) and, at the end, the SHA-256 of the file. `read(offset, length)` gives the bytes. `budget_mb` is the budget of the instance (0 or NaN = 192). `sha256` and `probe`, when both given, are the fingerprints taken during the copy: the file is not read again for them.
#[wasm_bindgen]
pub fn prepare_upload(size: f64, read: Function, name: &str, sha256: Option<String>, probe: Option<String>, budget_mb: f64) -> Result<js_sys::Array, JsValue> {
    let mut r = JsReader { read };
    let known = sha256.zip(probe);
    // the scan table is estimated before it is kept: a file that does not fit is refused in order (`error.memoryBudget`, phase `table`)
    let p = mzlab_core::upload::prepare_in(&mut r, size as u64, name, known, Some(&MemBudget::from_request(budget_mb))).map_err(|e| error_json(&e))?;
    let t = &p.table;
    // copied straight from the wasm memory into JS typed arrays, seen as bytes (little-endian, as wasm is): no byte copy in the wasm memory
    let f8 = |v: &[f64]| Uint8Array::new(&js_sys::Float64Array::from(v).buffer());
    let out = js_sys::Array::new();
    out.push(&Uint8Array::from(&t.level[..]));
    out.push(&Uint8Array::new(&js_sys::Int8Array::from(&t.polarity[..]).buffer()));
    out.push(&f8(&t.rt));
    out.push(&f8(&t.tic));
    out.push(&Uint8Array::from(&t.scans_json[..]));
    out.push(&JsValue::from_str(&t.source_json));
    out.push(&JsValue::from_str(&t.run_json));
    out.push(&JsValue::from_bool(t.hr1));
    out.push(&JsValue::from_str(&p.sha256));
    // the spectra the file declares: the page compares them with the ones the index holds (a truncated file lacks the rest)
    out.push(&JsValue::from_f64(p.table.declared as f64));
    Ok(out)
}

/// Numbers per peak written by `detect_peaks` (`mzlab_core::peakq::page_kernels`, one body with the app's `rpc` op `peaks`).
pub use mzlab_core::peakq::page_kernels::PEAK_FIELDS;

/// Peaks of a trace into `out` as records of `PEAK_FIELDS` numbers (`page_kernels::detect_peaks`); returns how many were written.
#[wasm_bindgen]
pub fn detect_peaks(rt: &[f64], y: &[f64], mode: u8, out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::detect_peaks(rt, y, mode, out)
}

/// The one-click integration of high-resolution traces into `out` (`page_kernels::auto_integrate`); returns how many peaks were written.
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn auto_integrate(rt: &[f64], y: &[f64], x0: f64, x1: f64, smooth: u32, snr: f64, area_unit: f64, out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::auto_integrate(rt, y, x0, x1, smooth, snr, area_unit, out)
}

/// Limits of the low-resolution peak at `at` into `out[0..2]` (`page_kernels::lr_edges`); 2, or 0.
#[wasm_bindgen]
pub fn lr_edges(rt: &[f64], y: &[f64], at: f64, mrm: bool, params: &[f64], out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::lr_edges(rt, y, at, mrm, params, out)
}

/// Quality of the peak between `lo` and `hi` into `out[0..3]` (`page_kernels::peak_quality`); 3, or 0.
#[wasm_bindgen]
pub fn peak_quality(rt: &[f64], y: &[f64], lo: u32, hi: u32, out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::peak_quality(rt, y, lo, hi, out)
}

fn write_trace(rt: &[f64], y: &[f64], px: u32, out: &mut [f64]) -> u32 {
    let keep = analysis::minmax_indices(rt, y, px as usize);
    let n = keep.len();
    if 2 * n > out.len() {
        return 0;
    }
    for (j, &i) in keep.iter().enumerate() {
        out[j] = r4(rt[i]);
        out[n + j] = r1(y[i]);
    }
    n as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn auto_integrate_is_the_core_result() {
        // three Gaussians on a flat baseline; the rows written are those of mzlab-core, and a short buffer keeps the first ones
        use mzlab_core::peakq_auto::{auto_integrate, AutoParams};
        let rt: Vec<f64> = (0..400).map(|i| f64::from(i) * 0.015).collect();
        let g = |t: f64, c: f64, h: f64| h * (-((t - c) / 0.05).powi(2) / 2.0).exp();
        let y: Vec<f64> = rt.iter().enumerate().map(|(i, &t)| g(t, 1.0, 8.0e4) + g(t, 2.5, 2.0e4) + g(t, 4.5, 1.0e5) + 500.0 + f64::from(i as u32 % 7) * 20.0).collect();
        let core = auto_integrate(&rt, &y, 0.0, 6.0, AutoParams::default());
        assert_eq!(core.len(), 3);
        let row = |f: f64| move |k: &mzlab_core::peakq_auto::AutoPeak| vec![k.lo as f64, k.hi as f64, k.base_lo, k.base_hi, k.area * f];
        let mut out = vec![0.0; 5 * 64];
        // counts x s by default (area_unit 0), counts x min when asked (1)
        let n = super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 0.0, &mut out) as usize;
        assert_eq!(out[..5 * n].to_vec(), core.iter().flat_map(row(60.0)).collect::<Vec<f64>>());
        let m = super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 1.0, &mut out) as usize;
        assert_eq!(out[..5 * m].to_vec(), core.iter().flat_map(row(1.0)).collect::<Vec<f64>>());
        let mut short = vec![0.0; 10];
        assert_eq!(super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 0.0, &mut short), 2);
        assert_eq!(short, core[..2].iter().flat_map(row(60.0)).collect::<Vec<f64>>());
    }

    #[test]
    fn version_matches_core() {
        assert_eq!(super::version(), mzlab_core::version());
    }

    #[test]
    fn trace_is_rt_then_y_rounded() {
        let mut out = [0.0; 4];
        let n = super::write_trace(&[0.123456, 1.0], &[10.04, 20.06], 0, &mut out);
        assert_eq!(n, 2);
        assert_eq!(out, [0.1235, 1.0, 10.0, 20.1]);
        assert_eq!(
            super::write_trace(&[0.0, 1.0], &[1.0, 2.0], 0, &mut [0.0; 3]),
            0
        );
    }
}
