//! On-demand library worker bridge. The worker reads a Blob or OPFS handle through
//! read(offset, length) -> Uint8Array and writes through write(offset, Uint8Array).
//! The page translates JSON errors with error_key and params.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_lib::error::{Error, Result};
use mzlab_lib::io::{Sink, Source};
use mzlab_lib::isofold::Isolation;
use mzlab_lib::read::{cache_budget, Library};
use mzlab_lib::search::{
    analogs, identity, AnalogHit, AnalogOpts, Hit, IdentityOpts, Measured, Query, Tol,
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

mod fdr;
mod importer;
pub(crate) use importer::scratch;
pub use importer::Importer;
mod finder;
mod identity_key;
mod matchset;
mod mspeditor;
mod transport;

pub(crate) fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

pub(crate) fn io_err() -> Error {
    Error::new("lib.err.io")
}

/// Version of the library engine, for the page to check the loaded `.wasm`.
#[wasm_bindgen]
pub fn version() -> String {
    "mzlib/1".to_string()
}

/// The text of `spectra.match` / `table.match` (`mzlab_lib::flowmatch`, the function `flow run` calls): `query` and `library` are the files as they are (the format is told from the
/// name and the content; a library may be an `.mzlib`), `params_json` the parameters of the step merged with the defaults of its descriptor. The `tree` algorithm is not served.
/// The error is the JSON `{"error_key", "params"}` text.
#[wasm_bindgen]
pub fn flow_match(
    step: &str,
    algorithm: &str,
    params_json: &str,
    query_name: &str,
    query: &[u8],
    library_name: &str,
    library: &[u8],
) -> std::result::Result<String, JsValue> {
    mzlab_lib::flowmatch::match_json(
        step,
        algorithm,
        params_json,
        (query_name, query),
        (library_name, library),
    )
    .map_err(|e| JsValue::from_str(&e))
}

/// The MGF of `spectra.lookup` (`mzlab_lib::flowmatch::lookup_json`, the function `flow run` calls): the entries of the library file that carry the value in the field `by`.
/// The error is the JSON `{"error_key", "params"}` text.
#[wasm_bindgen]
pub fn flow_lookup(
    params_json: &str,
    library_name: &str,
    library: &[u8],
) -> std::result::Result<String, JsValue> {
    mzlab_lib::flowmatch::lookup_json(params_json, (library_name, library))
        .map_err(|e| JsValue::from_str(&e))
}

/// `spectrum-compare/1` (`mzlab_lib::speccmp`, also `mzlab-cli spectrum compare`): the cosine of two `rebin=nominal` route answers; errors as `{"error_key", "params"}`.
#[wasm_bindgen]
pub fn spectrum_compare(
    params_json: &str,
    sides_json: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_lib::speccmp::compare_json(params_json, sides_json).map_err(|e| JsValue::from_str(&e))
}

/// `residual/1` (`mzlab_lib::specresid`, also `mzlab-cli spectrum residual` and the app's `specresidual` op): A minus the scaled B, the sides of `spectrum_compare`.
#[wasm_bindgen]
pub fn spectrum_residual(
    params_json: &str,
    sides_json: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_lib::specresid::residual_json(params_json, sides_json).map_err(|e| JsValue::from_str(&e))
}

/// `spectrum-export/1` (`mzlab_lib::specexport::export_json`, the function `mzlab-cli spectrum export` and the app's `specexport` op call): the file of the spectrum panel
/// (`format` mgf, msp, massbank or sirius) from the spectra and the parameters as JSON; the document holds the text, the errors, the warnings and the adduct written.
#[wasm_bindgen]
pub fn spectrum_export(
    format: &str,
    params_json: &str,
    spectrum_json: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_lib::specexport::export_json(format, params_json, spectrum_json)
        .map_err(|e| JsValue::from_str(&e))
}

/// `spectrum-export-options/1` (`mzlab_lib::specexport::options_text`, also the app's `specexportoptions` op and `mzlab-cli spectrum export --options`): the formats, the adducts
/// a file can name and the MassBank instrument type the analyzers of the file (a JSON list of names) suggest.
#[wasm_bindgen]
pub fn spectrum_export_options(analyzers_json: &str) -> std::result::Result<String, JsValue> {
    mzlab_lib::specexport::options_json(analyzers_json).map_err(|e| JsValue::from_str(&e))
}

/// `lib-default/1` (`mzlab_lib::pick`, also `mzlab-cli lib default` and the app's `libpick` op): the packages of the catalogue to download for the MS2 scans counted in the open files.
/// The error is the JSON `{"error_key", "params"}` text.
#[wasm_bindgen]
pub fn lib_pick(catalog_json: &str, counts_json: &str) -> std::result::Result<String, JsValue> {
    mzlab_lib::pick::pick_json(catalog_json, counts_json)
        .map_err(|e| JsValue::from_str(&e.to_json()))
}

/// Total bytes of block cache for all the open libraries: 64 MB, 32 MB on iPad and phones (the one place is `mzlab_lib::read`).
#[wasm_bindgen]
pub fn total_cache_budget(small_device: bool) -> f64 {
    cache_budget(small_device) as f64
}

/// Bytes held by JavaScript (an OPFS handle, a memory buffer, a Blob): `read(offset, length) -> Uint8Array`, `write(offset, Uint8Array)`.
pub(crate) struct JsIo {
    read: Option<Function>,
    write: Option<Function>,
    len: u64,
}

impl Source for JsIo {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, off: u64, buf: &mut [u8]) -> Result<()> {
        let end = off
            .checked_add(buf.len() as u64)
            .ok_or_else(|| Error::corrupt("truncated"))?;
        if end > self.len {
            return Err(Error::corrupt("truncated"));
        }
        let f = self.read.as_ref().ok_or_else(io_err)?;
        let v = f
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| io_err())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| io_err())?;
        if a.length() as usize != buf.len() {
            return Err(Error::corrupt("truncated"));
        }
        a.copy_to(buf);
        Ok(())
    }
}

fn is_quota_err(e: &JsValue) -> bool {
    let name = js_sys::Reflect::get(e, &"name".into())
        .ok()
        .and_then(|v| v.as_string());
    if name.as_deref() == Some("QuotaExceededError") {
        return true;
    }
    let msg = js_sys::Reflect::get(e, &"message".into())
        .ok()
        .and_then(|v| v.as_string())
        .or_else(|| e.as_string())
        .unwrap_or_default()
        .to_ascii_lowercase();
    msg.contains("storage full") || msg.contains("quotaexceeded")
}

impl Sink for JsIo {
    fn write_at(&mut self, off: u64, data: &[u8]) -> Result<()> {
        let f = self.write.as_ref().ok_or_else(io_err)?;
        let a = Uint8Array::from(data);
        f.call2(&JsValue::NULL, &(off as f64).into(), &a)
            .map_err(|e| {
                if is_quota_err(&e) {
                    io_err().with("detail", "quota")
                } else {
                    io_err()
                }
            })?;
        self.len = self.len.max(off + data.len() as u64);
        Ok(())
    }
}

#[wasm_bindgen]
pub struct Lib {
    pub(crate) inner: Library<JsIo>,
}

fn tol_of(v: f64, ppm: bool) -> Tol {
    if ppm {
        Tol::Ppm(v)
    } else {
        Tol::Da(v)
    }
}

fn meta_json<S: mzlab_lib::io::Source>(lib: &Library<S>, i: u32) -> Value {
    let m = lib.meta(i).unwrap_or_default();
    json!({"name": m.name, "type": m.adduct, "ce": m.ce, "inst": m.instrument, "formula": m.formula, "ik": m.inchikey,
           "smiles": m.smiles, "accession": m.accession, "authors": m.authors, "license": m.license})
}

fn merge(mut a: Value, b: Value) -> Value {
    if let (Some(x), Some(y)) = (a.as_object_mut(), b.as_object()) {
        for (k, v) in y {
            x.insert(k.clone(), v.clone());
        }
    }
    a
}

/// The isolation window of the scan when the page knows it (`window`: lowest and highest m/z).
fn scan_of(prec: f64, charge: Option<f64>, window: &[f64]) -> Option<Isolation> {
    let [lo, hi] = *window else { return None };
    let charge = charge.unwrap_or_default().abs().min(100.0) as u32;
    Some(Isolation {
        prec,
        lo,
        hi,
        charge,
    })
}

/// The scores before the isotope peaks were joined, as the page reads them; `null` when they were not.
pub(crate) fn measured_json(m: &Option<Measured>) -> Value {
    m.as_ref().map_or(Value::Null, |m| {
        json!({"ent": m.entropy, "cos": m.cosine, "explained": m.explained, "shared": m.shared})
    })
}

/// The answer of a search with the query as compared, and what its window held when its isotope peaks were joined.
fn answer(q: &Query, mut doc: Value) -> String {
    doc["query"] = json!({"mz": q.spec.mz, "it": q.spec.it});
    if let Some((_, i)) = &q.measured {
        doc["isotopes"] =
            json!({"isolated": i.isolated, "monoisotopic": i.mono, "joined": i.joined});
    }
    doc.to_string()
}

fn scope_json(lib: &Library<JsIo>, i: u32, analog: bool, tol: Tol) -> Value {
    let m = lib.meta(i).unwrap_or_default();
    let s = mzlab_lib::evidence_scope::Scope::ms2(&m.name, &m.inchikey, analog, lib.info().kind, tol);
    json!({"supported_resolution": s.resolution, "stereochemistry": mzlab_lib::evidence_scope::STEREO, "basis": s.basis})
}

fn hit_json(lib: &Library<JsIo>, h: &Hit, (charge, pol): (f64, i8), tol: Tol) -> Value {
    let z = mzlab_lib::matchres::charge::Evidence::of(&lib.meta(h.index).unwrap_or_default())
        .against(charge, pol);
    merge(
        meta_json(lib, h.index),
        json!({
            "pos": h.index, "scope": scope_json(lib, h.index, false, tol), "prec": h.prec, "polarity": h.pol, "lic": h.licence,
            "query_charge": z.query, "library_charge": z.reference, "charge_check": z.status(),
            "ent": h.entropy, "entDn": h.entropy_denoised, "cos": h.cosine, "forward": h.forward, "reverse": h.reverse, "shared": h.shared, "explained": h.explained, "measured": measured_json(&h.measured), "nlShared": h.nl_shared,
            "dprec": h.dprec, "pairs": h.pairs.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>(), "mz": h.spec.mz, "it": h.spec.it,
        }),
    )
}

fn analog_json(lib: &Library<JsIo>, h: &AnalogHit) -> Value {
    merge(
        meta_json(lib, h.index),
        json!({
            "pos": h.index, "scope": scope_json(lib, h.index, true, Tol::Ppm(0.0)), "prec": h.prec, "polarity": h.pol, "lic": h.licence,
            "mcos": h.mc.cosine, "matched": h.mc.matched, "shifted": h.mc.shifted, "delta": h.mc.delta, "coinc": h.coinc, "measured": measured_json(&h.measured), "hybrid": h.hybrid,
            "mz": h.spec.mz, "it": h.spec.it,
            "pairs": h.mc.pairs.iter().map(|p| json!([p.0, p.1, p.2])).collect::<Vec<_>>(),
            "qa": {"mz": h.mc.a_top.mz, "it": h.mc.a_top.it}, "la": {"mz": h.mc.b_top.mz, "it": h.mc.b_top.it},
        }),
    )
}

#[wasm_bindgen]
impl Lib {
    /// Opens a `.mzlib` of `size` bytes read through `read(offset, length)`.
    pub fn open(read: Function, size: f64, cache_bytes: f64) -> std::result::Result<Lib, JsValue> {
        let src = JsIo {
            read: Some(read),
            write: None,
            len: size as u64,
        };
        Library::open(src, cache_bytes as usize)
            .map(|inner| Lib { inner })
            .map_err(js_err)
    }

    pub fn set_cache_budget(&self, bytes: f64) {
        self.inner.set_cache_budget(bytes as usize);
    }

    pub fn n_spectra(&self) -> u32 {
        self.inner.n_spectra()
    }

    /// Checks every block and page against its CRC (a sound file or `lib.err.corrupt`).
    pub fn verify(&self) -> std::result::Result<(), JsValue> {
        self.inner.verify().map_err(js_err)
    }

    /// Identity: the best `top` spectra of the polarity (`pol`: 1, -1, 0 = any) within the precursor tolerance (ppm or Da); `min_shared` 1 leaves out the weak ones (`Hit::is_weak`) and counts them in `weak`.
    #[allow(clippy::too_many_arguments)]
    pub fn identity(
        &self,
        prec: f64,
        pol: i32,
        mz: &[f64],
        it: &[f64],
        tol: f64,
        ppm: bool,
        frag: f64,
        top: u32,
        min_shared: u32,
        charge: Option<f64>,
        window: &[f64],
    ) -> std::result::Result<String, JsValue> {
        let w = tol_of(tol, ppm).window(prec);
        let scan = (scan_of(prec, charge, window), frag.into());
        let Some(q) = Query::of_scan(prec, w, pol as i8, (mz, it), scan) else {
            return Ok(
                json!({"results": [], "weak": 0, "query": {"mz": [], "it": []}}).to_string(),
            );
        };
        let hits = identity(
            &self.inner,
            &q,
            &IdentityOpts {
                prec_tol: tol_of(tol, ppm),
                frag_da: frag,
                pol: pol as i8,
                top: top as usize,
            },
        )
        .map_err(js_err)?;
        let (kept, weak): (Vec<&Hit>, Vec<&Hit>) =
            hits.iter().partition(|h| min_shared == 0 || !h.is_weak());
        Ok(answer(
            &q,
            json!({"results": kept.iter().map(|h| hit_json(&self.inner, h, (charge.unwrap_or_default(), pol as i8), tol_of(tol, ppm))).collect::<Vec<_>>(), "weak": weak.len()}),
        ))
    }

    /// Best identity and its rivals (the next seven spectra and, when they are all the same compound, the first of another), without peaks. For single-library callers `alt` compares connectivity blocks when both are known,
    /// otherwise normalized names. The browser uses all `rivals` to compute its own confidence margin across libraries.
    // The parameters are the page's call signature (wasm_bindgen API).
    #[allow(clippy::too_many_arguments)]
    pub fn best(
        &self,
        prec: f64,
        pol: i32,
        mz: &[f64],
        it: &[f64],
        tol: f64,
        ppm: bool,
        frag: f64,
        charge: Option<f64>,
        window: &[f64],
    ) -> std::result::Result<String, JsValue> {
        let w = tol_of(tol, ppm).window(prec);
        let scan = (scan_of(prec, charge, window), frag.into());
        let Some(q) = Query::of_scan(prec, w, pol as i8, (mz, it), scan) else {
            return Ok("null".into());
        };
        let o = IdentityOpts {
            prec_tol: tol_of(tol, ppm),
            frag_da: frag,
            pol: pol as i8,
            top: identity_key::SEARCHED,
        };
        identity_key::best(&self.inner, &q, &o).map_err(js_err)
    }

    /// Analogues (modified cosine): the best `top`.
    // The parameters are the page's call signature (wasm_bindgen API).
    #[allow(clippy::too_many_arguments)]
    pub fn analogs(
        &self,
        prec: f64,
        pol: i32,
        mz: &[f64],
        it: &[f64],
        frag: f64,
        max_delta: f64,
        top: u32,
        charge: Option<f64>,
        window: &[f64],
    ) -> std::result::Result<String, JsValue> {
        let scan = (scan_of(prec, charge, window), frag.into());
        let Some(q) = Query::of_scan(prec, 0.0, pol as i8, (mz, it), scan) else {
            return Ok(json!({"results": [], "query": {"mz": [], "it": []}}).to_string());
        };
        let o = AnalogOpts {
            frag_da: frag,
            pol: pol as i8,
            max_delta,
            top: top as usize,
            ..AnalogOpts::default()
        };
        let hits = analogs(&self.inner, &q, &o).map_err(js_err)?;
        Ok(answer(
            &q,
            json!({"results": hits.iter().map(|h| analog_json(&self.inner, h)).collect::<Vec<_>>()}),
        ))
    }
}

/// Test hook: the supervisor of the page must recover from a dead instance (`panic = "abort"` turns this into a trap).
#[wasm_bindgen]
pub fn crash() {
    panic!("crash hook");
}

/// Report the same signed CCS difference as the CLI after the search has ranked its hits.
#[wasm_bindgen]
pub fn library_ccs_delta(name: &str, observed: f64) -> Option<f64> {
    use mzlab_lib::matchres::{ccs_delta_pct, reference_ccs};
    ccs_delta_pct(observed, reference_ccs(name)?)
}
