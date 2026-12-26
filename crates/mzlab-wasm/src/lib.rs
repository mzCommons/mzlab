//! wasm-bindgen bridge. It runs only inside a Web Worker; the main thread gets ready-to-draw arrays.
//!
//! Every answer is written into a `Float64Array` the caller provides (the worker recycles them, so no allocation per frame):
//! `[rt(n), y(n)]` for chromatograms and `[n_total, count, (sid, rt, k, mz(k), y(k)) per scan]` for spectra. Errors are JSON
//! `{"error_key": ..., "params": {...}}` strings (the page translates the key), never a text.
#![forbid(unsafe_code)]
mod background_cr;
mod budget_js;
mod diff;
mod info;
mod items;
mod labels;
mod method;
mod xicbin;
use js_sys::{Function, Uint8Array};
pub(crate) use mzlab_core::coalesce::Accorpa;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{analysis, budget::MemBudget, mzml};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
mod adduct;
mod blocks;
mod cache;
mod centroids;
mod counted;
mod courier;
pub mod external;
mod fingerprints;
mod first_mzml;
mod gunzip;
mod index_js;
mod io_js;
mod kernels;
mod natives;
mod natives_engine;
mod natives_samples;
mod natives_xic;
mod panic;
mod parent_ms2;
mod peak_area;
mod scans;
mod source_check;
mod streamed;
mod zip;
pub(crate) use blocks::js_blocks;
pub(crate) use index_js::f64s;
pub use index_js::{build_mzidx, prepare_upload};
pub(crate) use io_js::{BlockWriter, JsReader};
pub use kernels::{auto_integrate, detect_peaks, lr_edges, peak_quality, PEAK_FIELDS};
pub use peak_area::{blank_ratio, noise_floor, peak_area, window_end};

/// Version of the engine (core crate), for the page to show and to check the loaded .wasm.
#[wasm_bindgen]
pub fn version() -> String {
    mzlab_core::version().to_string()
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
    pub(crate) cache_cap: usize,
    pub(crate) work_cap: usize, // work_cap: what the files opened whole may hold together
    /// The slots read straight from the files of a maker (`natives.rs`).
    pub(crate) nat: natives::Natives,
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
        mzlab_core::routes_open::open_slot(&mut self.idx, slot, None, || {
            Ok((JsReader { read: read.clone() }, size as u64))
        })
        .map_err(|e| error_json(&e))
    }

    /// `slot` over the index already open in `from` (the same `.mzidx`, read through `read`): the slots of one file share its scan table instead of
    /// parsing it again (`Index::over`). "" when `from` holds none: the caller opens it with `open_index`.
    pub fn share_index(&mut self, slot: u32, from: u32, read: Function) -> String {
        if slot == from || !self.idx.contains_key(&from) {
            return String::new();
        }
        mzlab_core::routes_open::open_slot(&mut self.idx, slot, Some(from), || {
            Ok((JsReader { read: read.clone() }, 0))
        })
        .unwrap_or_default()
    }

    /// Makes the item at `slot` the polarity part of a mixed file (`1` or `-1`; anything else = the whole file).
    pub fn set_polarity(&mut self, slot: u32, pol: i32) {
        if let Some(r) = self.idx.get_mut(&slot) {
            r.pol = [1, -1].contains(&pol).then_some(pol as i8);
        }
    }

    /// Makes the item at `slot`, just opened, the experiment `tag` of a mixed file (`file#tag`): `Index::keep_part`.
    pub fn set_part(&mut self, slot: u32, tag: &str) {
        if let Some(r) = self.idx.get_mut(&slot) {
            r.idx.keep_part(tag);
        }
    }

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
    pub fn spectrum_exact(
        &mut self,
        slot: u32,
        query: &str,
        read: Function,
    ) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Ok(String::new());
        };
        r.mzml_route(
            "/api/spectrum",
            &Query::parse(query),
            &mut self.nat.src(slot, read, 0.0)?.0,
        )
        .map(|a| a.unwrap_or_default())
        .map_err(|e| error_json(&e))
    }

    /// The SRM transitions of the file at `slot` (`[{id, q1, q3, ce, name, dwell, rt, y}]`), from the chromatograms of its mzML (`api/mrm`).
    pub fn mrm(&mut self, slot: u32, size: f64, read: Function) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        };
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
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

/// The files of the session as the page describes them: `[{slot, label, time, full}]`, in session order.
pub(crate) fn session_items(
    items: &str,
) -> Result<Vec<mzlab_core::originroute::ItemMeta>, JsValue> {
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
        let ask = Ask {
            k: k as i64,
            mz,
            parent,
            rt0: num("rt0")?,
            rt1: num("rt1")?,
            formula: q.some("formula"),
        };
        match origin_route(&metas, &mut self.idx, &ask).map_err(|e| error_json(&e))? {
            Some(rep) => Ok(mzlab_core::jsonb::write(&rep)),
            None => Ok(String::new()),
        }
    }

    /// `api/subxic` of the high-resolution survey in `slot` (the item `k` of the session): empty = Python's (not high resolution, a request Python refuses).
    pub fn subxic(&mut self, slot: u32, k: i32, query: &str) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Ok(String::new());
        };
        let out = mzlab_core::subxic::subxic(r, k as i64, &Query::parse(query))
            .map_err(|e| error_json(&e))?;
        Ok(out.unwrap_or_default())
    }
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
    mzlab_core::elements::formula_mz_ext(
        formula,
        if adduct.is_empty() {
            None
        } else {
            Some(adduct)
        },
    )
    .map_err(|e| error_json(&e))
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
