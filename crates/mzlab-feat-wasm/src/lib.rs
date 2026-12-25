//! wasm-bindgen bridge of `mzlab-feat`. It runs only inside the Web Worker of mzFinder (`TP_Mine/files/feat-worker.js`), as a `.wasm` of its own that is
//! imported only when mzFinder is on. The `.mzidx` files are never held whole: the worker gives `read(k, offset, length) -> Uint8Array` for file `k` (an OPFS
//! sync handle). Outputs are byte arrays (`.mzfeatf`, `.mzfeat`); errors are JSON `{"error_key": ..., "params": {...}}` strings (the page translates the key).
//! The steps themselves are in `run`, shared with the native example, so the browser and the desktop write the same bytes.
#![forbid(unsafe_code)]
// the .wasm of `finder` (or `finder_msn`) alone has no step that writes to a sink or reads the stored files
#![cfg_attr(
    not(any(
        feature = "detect",
        feature = "proofs",
        feature = "untargeted"
    )),
    allow(dead_code)
)]
use js_sys::{Array, Function, Uint8Array};
#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted"))]
use mzlab_core::budget::MemBudget;
use mzlab_core::budget::{Hashing, WriteAt};
use mzlab_core::error::{Error, Result};
#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted", feature = "quant_targets"))]
use mzlab_core::idxread::Index;
use mzlab_core::idxread::ReadAt;
#[cfg(feature = "proofs")]
use mzlab_feat::{store::Slice, tp::TpRoles};
use mzlab_core::json::Out;
use mzlab_feat::slabs::Stored;
use wasm_bindgen::prelude::*;
#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted", feature = "flow_ms2", feature = "quant_targets"))]
mod blocks_js;
#[cfg(feature = "finder")]
pub mod finder;
#[cfg(feature = "finder_edge")]
pub mod finder_edge;
#[cfg(feature = "finder_msn")]
pub mod msn;
pub mod progress_js;
// the plain modules live in `mzlab-ops`; re-exported under their old paths
pub use mzlab_ops::run::feat::{estimate, run, run_evid, run_tp};
#[cfg(any(feature = "detect", feature = "untargeted"))]
pub use mzlab_ops::run::feat::cache;
#[cfg(feature = "detect")]
pub use mzlab_ops::run::feat::{family, run_estimate};
#[cfg(feature = "interp")]
pub use mzlab_ops::run::feat::interp;
#[cfg(feature = "untargeted")]
pub use mzlab_ops::run::feat::untargeted;
#[cfg(any(feature = "detect", feature = "untargeted"))]
mod cache_js;
#[cfg(feature = "detect")]
mod family_js;
#[cfg(feature = "interp")]
mod interp_js;
#[cfg(feature = "detect")]
mod estimate_js;
#[cfg(feature = "detect")]
mod estimate_opt_js;
#[cfg(feature = "proofs")]
mod run_dig_js;
#[cfg(feature = "proofs")]
mod run_tp_js;
#[cfg(feature = "proofs")]
pub use mzlab_ops::run::feat::state;
#[cfg(feature = "detect")]
mod run_meta_js;
pub mod spill_js; pub mod series_js;
#[cfg(any(feature = "flow_ms2", feature = "flow_formula"))]
pub mod run_ms2;
#[cfg(any(feature = "flow_ms2", feature = "flow_formula", feature = "flow_tab", feature = "flow_stat"))]
mod run_read;
#[cfg(feature = "flow_ms2")]
mod run_noise;
#[cfg(feature = "flow_ms2")]
mod run_why;
#[cfg(feature = "flow_tab")]
pub mod run_tab;
#[cfg(feature = "flow_reports")]
pub mod run_reports;
#[cfg(feature = "flow_stat")]
pub mod run_mrm;
#[cfg(feature = "flow_stat")]
pub mod run_stat;
#[cfg(feature = "flow_compare")]
pub mod run_compare;
#[cfg(feature = "flow_kinclass")]
pub mod run_kinclass;
#[cfg(feature = "flow_pillars")] pub mod run_pillars;
#[cfg(feature = "flow_scheme")] pub mod run_scheme;
#[cfg(feature = "flow_trend")]
pub mod run_trend;
#[cfg(feature = "flow_package")] pub mod run_package;
#[cfg(feature = "flow_methods")] pub mod run_methods;
#[cfg(feature = "quant_targets")]
pub mod run_quant;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "mzfeat-wasm/1";
fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

/// Version of the bridge and of the feature engine: `mzfeat-wasm/1 feat=3`.
#[wasm_bindgen]
pub fn version() -> String {
    format!("{BRIDGE} feat={}", mzlab_feat::FEAT_VERSION)
}

/// Bytes of the linear memory of this WASM instance (0 off wasm32): the CI guards its peak per phase (`tests/test_guardie_memoria.py`).
#[wasm_bindgen]
pub fn memory_bytes() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        (core::arch::wasm32::memory_size(0) * 65536) as f64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0.0
    }
}

/// Version of the crate `mzlab-feat` inside this `.wasm` (`x.y.z`): the page compares it with the one the gate of quality was measured on.
#[wasm_bindgen]
pub fn crate_version() -> String {
    mzlab_feat::CRATE_VERSION.to_string()
}

/// Bytes of file `k` held by JavaScript: `read(k, offset, length) -> Uint8Array`.
struct JsReader {
    read: Function,
    k: u32,
}

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let io = || Error::new("error.io");
        let v = self
            .read
            .call3(
                &JsValue::NULL,
                &self.k.into(),
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| io())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| io())?;
        if a.length() as usize != buf.len() {
            return Err(Error::new("error.badIndex"));
        }
        a.copy_to(buf);
        Ok(())
    }
}

#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted", feature = "flow_ms2", feature = "quant_targets"))]
/// Index `k` of `together` open at the same time (their blocks share one budget, `blocks_js::shape`).
fn open_in(read: &Function, k: usize, size: f64, together: usize) -> Result<Index<Box<dyn ReadAt>>> {
    Index::open(blocks_of(read, k, size, together), size as u64)
}

#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted", feature = "flow_ms2", feature = "quant_targets"))]
/// The reader of index `k` that `open_in` opens: boxed, the one reader type of every index of this module (`lrscreen::Centroids` is boxed too).
fn blocks_of(read: &Function, k: usize, size: f64, together: usize) -> Box<dyn ReadAt> {
    let r = JsReader {
        read: read.clone(),
        k: k as u32,
    };
    Box::new(blocks_js::Blocks::over(r, size as u64, together))
}

#[cfg(any(feature = "detect", feature = "proofs", feature = "untargeted", feature = "flow_ms2", feature = "quant_targets"))]
fn open_one(read: &Function, k: usize, size: f64) -> Result<Index<Box<dyn ReadAt>>> {
    open_in(read, k, size, 1)
}

#[cfg(any(feature = "detect", feature = "proofs"))]
/// Every index of the series, all open together.
fn open_all(read: &Function, sizes: &[f64]) -> Result<Vec<Index<Box<dyn ReadAt>>>> {
    (0..sizes.len())
        .map(|k| open_in(read, k, sizes[k], sizes.len()))
        .collect()
}

/// Where an output goes: `write(offset, bytes: Uint8Array)` in JavaScript (an OPFS sync handle), called in order; without `write`, into `held`
/// (`align_series`, which returns the bytes through the same steps as `align_series_to`).
struct JsSink {
    write: Option<Function>,
    held: Vec<u8>,
}

impl WriteAt for JsSink {
    fn write_at(&mut self, off: u64, data: &[u8]) -> Result<()> {
        let Some(write) = &self.write else {
            return self.held.write_at(off, data);
        };
        write
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &Uint8Array::from(data),
            )
            .map(|_| ())
            .map_err(|_| Error::new("error.io"))
    }
}

/// `{"bytes": N, "sha256": "..."}`: what a step that wrote to a sink returns instead of the bytes.
fn written(bytes: u64, sha256: &str) -> String {
    let mut o = Out::default();
    o.raw("{\"bytes\":").int(bytes as i64);
    o.raw(",\"sha256\":").str(sha256).raw("}");
    o.0
}

/// Runs `step` on a hashing sink over `write` and gives back `{bytes, sha256}`.
fn to_sink(
    write: Function,
    step: impl FnOnce(&mut Hashing<JsSink>) -> Result<()>,
) -> std::result::Result<String, JsValue> {
    let mut sink = Hashing::new(JsSink { write: Some(write), held: Vec::new() });
    step(&mut sink).map_err(js_err)?;
    let (_, n, sha) = sink.finish();
    Ok(written(n, &sha))
}

/// The `.mzfeatf` of a series held in JavaScript (an `Array` of `Uint8Array`): a copy of one file is made when it is asked for and dropped after use.
struct JsStored {
    files: Array,
}

impl Stored for JsStored {
    fn count(&self) -> usize {
        self.files.length() as usize
    }
    fn bytes(&mut self, k: usize) -> Result<Vec<u8>> {
        Ok(self.file(k).to_vec())
    }
    fn part(&mut self, k: usize) -> Result<Option<(Box<dyn ReadAt + '_>, u64)>> {
        let a = self.file(k);
        let size = a.length() as u64;
        Ok(Some((Box::new(JsPart(a)), size)))
    }
}

impl JsStored {
    /// File `k` as the page holds it: `new Uint8Array(x)` would copy a `Uint8Array` whole, so only another kind of value (an `ArrayBuffer`) is wrapped.
    fn file(&self, k: usize) -> Uint8Array {
        self.files
            .get(k as u32)
            .dyn_into()
            .unwrap_or_else(|v| Uint8Array::new(&v))
    }
}

/// One `.mzfeatf` held in JavaScript read by parts: only the bytes asked for cross into the module.
struct JsPart(Uint8Array);

impl ReadAt for JsPart {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let end = off
            .checked_add(buf.len() as u64)
            .filter(|&e| e <= self.0.length() as u64)
            .ok_or_else(|| Error::new("error.badIndex"))?;
        self.0.subarray(off as u32, end as u32).copy_to(buf);
        Ok(())
    }
}

#[cfg(feature = "detect")]
/// L1-L3 of one file (`.mzidx` of `size` bytes read with `read`): the bytes of its `.mzfeatf`. `recipe` is `{"polarity": 1|-1|null, "mode": "ion"|"family"}`.
#[wasm_bindgen]
pub fn detect_file(
    read: Function,
    size: f64,
    name: &str,
    recipe: &str,
) -> std::result::Result<Vec<u8>, JsValue> {
    let mut ix = open_one(&read, 0, size).map_err(js_err)?;
    let r = run::recipe_for(recipe, &mut ix).map_err(js_err)?;
    run::detect(&mut ix, name, &r).map_err(js_err)
}

#[cfg(feature = "detect")]
/// L1-L3 of one file written to `write(offset, bytes)`: `{"bytes", "sha256"}` of the `.mzfeatf`. `progress(done, total)` (optional) is called at most once per 1 % of the peaks.
/// A file whose detection does not fit in `budget_mb` (0 or absent: the default of the `.wasm`) is refused first (`estimate::detect_fits`). `original`: `run::Source`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)] // signature of the page
pub fn detect_file_to(
    read: Function, size: f64, name: &str, recipe: &str, write: Function, progress: Option<Function>, budget_mb: Option<f64>, original: Option<String>,
) -> std::result::Result<String, JsValue> {
    let mut ix = open_one(&read, 0, size).map_err(js_err)?;
    let r = run::recipe_for(recipe, &mut ix).map_err(js_err)?;
    estimate::detect_fits(&mut ix, &r, mzlab_core::budget::MemBudget::from_request(budget_mb.unwrap_or(0.0)).cap()).map_err(js_err)?;
    to_sink(write, |sink| progress_js::detect_to(&mut ix, (name, original), &r, sink, progress))
}

#[cfg(feature = "detect")]
/// Preview of one file: detection with the numbers of `recipe`, the estimated noise floor, tolerance and peak width with their proofs, the histogram of
/// the heights and three example traces, as JSON (`mzlab_feat::params::preview_json`). Without `floor` in the recipe the floor is the estimated one.
#[wasm_bindgen]
pub fn preview_file(
    read: Function,
    size: f64,
    recipe: &str,
) -> std::result::Result<String, JsValue> {
    let mut ix = open_one(&read, 0, size).map_err(js_err)?;
    let r = run::recipe_for(recipe, &mut ix).map_err(js_err)?;
    run::preview(&mut ix, &r, run::floor_given(recipe)).map_err(js_err)
}

#[cfg(feature = "detect")]
/// `features.estimate` of the Flow on one file: the `estimates/1` text (`run_estimate::estimate_of`, the function `flow run` calls) of the index read
/// as `read(0, offset, length)`, `name` the name of its source, `params` the JSON object of the parameters the plan writes. Errors are JSON `{"error_key","params"}`.
#[wasm_bindgen]
pub fn flow_estimate(
    read: Function,
    size: f64,
    name: &str,
    params: &str,
) -> std::result::Result<String, JsValue> {
    let mut ix = open_one(&read, 0, size).map_err(js_err)?;
    let given = mzlab_feat::flow_ms2::json_params(params).map_err(js_err)?;
    run_estimate::estimate_of(&mut ix, name, &given)
        .map(|(text, _)| text)
        .map_err(js_err)
}

#[cfg(feature = "detect")]
/// The blank level per m/z band of `estimate` (`mzlab_core::estimates_blank::route`): `{"files": [estimates/1 ...], "samples": samples/1 or null}` in, the `blank` member out.
#[wasm_bindgen]
pub fn estimate_blank(body: &str) -> std::result::Result<String, JsValue> {
    mzlab_core::estimates_blank::route(body).map_err(js_err)
}

#[cfg(feature = "detect")]
/// Drift of the RT of the parent along a series: `files` = the `.mzfeatf` of its files (an `Array` of `Uint8Array`), `parent_mz` the m/z of its ion,
/// `base_rt_tol` the tolerance from the width of the peaks (NaN = none). JSON `{drift, n, rts, rt_tol}` (`mzlab_feat::params_drift`): `rt_tol` = max(width, drift).
#[wasm_bindgen]
pub fn drift_series(
    files: Array,
    parent_mz: f64,
    base_rt_tol: f64,
) -> std::result::Result<String, JsValue> {
    let mut src = JsStored { files };
    let mut all = Vec::new();
    for k in 0..src.count() {
        let bytes = src.bytes(k).map_err(js_err)?;
        all.push(mzlab_feat::store::read_file(&bytes).map_err(js_err)?.0);
    }
    let refs: Vec<&mzlab_feat::table::FileFeatures> = all.iter().collect();
    let d = mzlab_feat::params_drift::parent_drift(&refs, parent_mz);
    Ok(mzlab_feat::params_drift::drift_json(&d, base_rt_tol))
}

#[cfg(feature = "proofs")]
/// The hypotheses of a parent searched in a series: kept in the memory of the worker for `build_evidence`.
#[wasm_bindgen]
pub struct Hypotheses {
    inner: run::HypoRun,
}

#[cfg(feature = "proofs")]
#[wasm_bindgen]
impl Hypotheses {
    /// The registry `hypotheses/3` as JSON (hypotheses with sources, formula, m/z and outcome).
    pub fn registry_json(&self) -> String {
        self.inner.registry.to_json()
    }
    /// The state the proofs need, as bytes (`load_hypotheses` gives the object back in another worker).
    pub fn state(&self) -> Vec<u8> {
        state::dump(&self.inner)
    }
    /// Hypotheses searched.
    pub fn tried(&self) -> u32 {
        self.inner.result.tried
    }
    /// Hypotheses with a peak in at least one file.
    pub fn found(&self) -> u32 {
        self.inner.result.found
    }
}

#[cfg(feature = "proofs")]
/// The hypotheses of a run made in another worker, from `Hypotheses.state()`: all that `build_evidence_to` reads.
#[wasm_bindgen]
pub fn load_hypotheses(state: &[u8]) -> std::result::Result<Hypotheses, JsValue> {
    Ok(Hypotheses {
        inner: state::load(state).map_err(js_err)?,
    })
}

#[cfg(feature = "proofs")]
/// L7: hypotheses of `parent` (formula) from the rules (`regole_tp_3.json` bytes), searched in every file. `structure` is the `grafo/1` JSON of the SMILES of the parent
/// (with `"profile"` to choose the profile of the rules), or empty text. `parent_rt` NaN = the whole run.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn run_hypotheses(
    files: Array,
    read: Function,
    sizes: Vec<f64>,
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: f64,
    recipe: &str,
) -> std::result::Result<Hypotheses, JsValue> {
    let mut ix = open_all(&read, &sizes).map_err(js_err)?;
    let r = match ix.first_mut() {
        Some(first) => run::recipe_for_fixed(recipe, first),
        None => run::recipe_from_json(recipe),
    }
    .map_err(js_err)?;
    let rt = parent_rt.is_finite().then_some(parent_rt);
    let mut src = JsStored { files };
    let inner = run::hypotheses_stored(&mut ix, &mut src, rules, structure, parent, rt, &r)
        .map_err(js_err)?;
    Ok(Hypotheses { inner })
}

#[cfg(feature = "proofs")]
/// L8-L9: the graph of the proofs on the `.mzfeat` of the series, read by offsets with `table_read(offset, length)`, written to `write(offset, bytes)`:
/// `{"bytes", "sha256"}` of the `.mzfeat` with the `evid` section. `minutes[k]` is the treatment time of file `k` (NaN = a control); `parent_mz` NaN = no
/// parent in the table. `samples` (optional) is a `samples/1`: gate 1 of the products then reads the roles of the files. `stored` (the `.mzfeatf` of the series, in the order of
/// the indexes) with `mzidx_read`/`mzidx_sizes` (the `.mzidx` of the same files, read by offsets) let the proofs measure the rows: isotope patterns, MS2 purity, the share of the MS2
/// the parent explains and its fragments; without them the bytes are the ones of before. The same bytes whatever `budget_mb` (0/NaN = 192): the graph whole, or made identity by identity (`error.memoryBudget` if not even so).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)] // signature of the page
pub fn build_evidence_to(
    table_read: Function,
    table_size: f64,
    hypotheses: &Hypotheses,
    minutes: Vec<f64>,
    parent_mz: f64,
    parent_rt: f64,
    recipe: &str,
    write: Function,
    budget_mb: f64,
    campioni: Option<String>,
    stored: Option<Array>,
    mzidx_read: Option<Function>,
    mzidx_sizes: Option<Vec<f64>>,
) -> std::result::Result<String, JsValue> {
    let r = run::recipe_from_json(recipe).map_err(js_err)?;
    let parent = (parent_mz.is_finite() && parent_rt.is_finite()).then_some((parent_mz, parent_rt));
    let budget = MemBudget::from_request(budget_mb);
    let mut table = JsReader {
        read: table_read,
        k: 0,
    };
    let roles = TpRoles::opt_for_table(campioni.as_deref(), &mut table, table_size as u64);
    let roles = roles.map_err(js_err)?;
    to_sink(write, |sink| {
        let size = table_size as u64;
        let mut files = stored.map(|files| JsStored { files });
        let sizes = mzidx_sizes.unwrap_or_default();
        let mut open = |k: usize| {
            let size = *sizes.get(k).ok_or_else(|| Error::new("error.badIndex"))?;
            open_one(mzidx_read.as_ref().expect("read"), k, size)
        };
        let src = match (files.as_mut(), mzidx_read.is_some() && !sizes.is_empty()) {
            (Some(stored), true) => Some(run::RowSources { stored, open: &mut open, ranking: None }),
            _ => None,
        };
        run::evidence_sources_to(
            &mut table,
            size,
            &hypotheses.inner,
            &minutes,
            roles.as_ref(),
            parent,
            &r,
            &budget,
            src,
            sink,
        )
    })
}

#[cfg(feature = "proofs")]
/// L8-L9 with the bytes in and out as wholes (small series and tests; the page uses `build_evidence_to`).
#[wasm_bindgen]
pub fn build_evidence(
    table: &[u8],
    hypotheses: &Hypotheses,
    minutes: Vec<f64>,
    parent_mz: f64,
    parent_rt: f64,
    recipe: &str,
    campioni: Option<String>,
) -> std::result::Result<Vec<u8>, JsValue> {
    let r = run::recipe_from_json(recipe).map_err(js_err)?;
    let roles = TpRoles::opt_for_table(campioni.as_deref(), &mut Slice(table), table.len() as u64);
    let roles = roles.map_err(js_err)?;
    let parent = (parent_mz.is_finite() && parent_rt.is_finite()).then_some((parent_mz, parent_rt));
    let budget = MemBudget::from_request(f64::NAN);
    let mut out = Vec::new();
    let mut at = mzlab_feat::store::Slice(table);
    run::evidence_roles_to(
        &mut at,
        table.len() as u64,
        &hypotheses.inner,
        &minutes,
        roles.as_ref(),
        parent,
        &r,
        &budget,
        &mut out,
    )
    .map_err(js_err)?;
    Ok(out)
}

#[cfg(feature = "untargeted")]
/// The pipeline after mzmine 3.9.0 on one file (`.mzidx` of `size` bytes read with `read`) written to `write(offset, bytes)` as a `.mzfeatf`: `{"bytes", "sha256"}`.
/// `params` is the recipe `{"engine": "untargeted", "adap": {...}, "resolve": {...}, ...}` (`mzlab_feat::untargeted::pipeline::UntParams`).
#[wasm_bindgen]
pub fn detect_untargeted_to(
    read: Function,
    size: f64,
    name: &str,
    params: &str,
    write: Function,
) -> std::result::Result<String, JsValue> {
    let p = mzlab_feat::untargeted::pipeline::UntParams::from_json(params).map_err(js_err)?;
    let mut ix = open_one(&read, 0, size).map_err(js_err)?;
    to_sink(write, |sink| untargeted::detect_to(&mut ix, name, &p, sink))
}

#[cfg(feature = "untargeted")]
/// Join and gap filling of the `.mzfeatf` of a series (an `Array` of `Uint8Array`, in the order of the indexes) written to `write(offset, bytes)` as the `.mzfeat`:
/// `{"bytes", "sha256"}`. `budget_mb` 0/NaN = 192; past it the step answers `error.memoryBudget`.
#[wasm_bindgen]
pub fn align_untargeted_to(
    files: Array,
    read: Function,
    sizes: Vec<f64>,
    params: &str,
    write: Function,
    budget_mb: f64,
) -> std::result::Result<String, JsValue> {
    let p = mzlab_feat::untargeted::pipeline::UntParams::from_json(params).map_err(js_err)?;
    let budget = MemBudget::from_request(budget_mb);
    let mut src = JsStored { files };
    let open = |k| {
        let size = *sizes.get(k).ok_or_else(|| Error::new("error.badIndex"))?;
        open_one(&read, k, size)
    };
    to_sink(write, |sink| {
        untargeted::align_to(&mut src, &budget, &p, open, sink)
    })
}

#[cfg(feature = "untargeted")]
/// Candidate elemental compositions of the feature at `feature_mz` (its monoisotopic peak) in the spectrum `(mz, y)`: the JSON `formula_id/1` of
/// `mzlab_feat::untargeted::formula_id` (charge and pattern from the isotope finder, formulas from the exact mass, the choice of the program with its reasons).
/// `params` is `{"ion","z","tol_ppm","elements","nitrogen","rdb_min","max_results"}` (all optional).
#[wasm_bindgen]
pub fn untargeted_formula_id(
    mz: Vec<f64>,
    y: Vec<f64>,
    feature_mz: f64,
    params: &str,
) -> std::result::Result<String, JsValue> {
    use mzlab_feat::untargeted::formula_id::{identify, to_json, Opts};
    let o = Opts::from_json(params).map_err(js_err)?;
    identify(&mz, &y, feature_mz, &o)
        .map(|r| to_json(&r))
        .map_err(js_err)
}
