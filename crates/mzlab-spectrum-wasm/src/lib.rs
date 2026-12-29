//! wasm-bindgen bridge of the rare questions on one spectrum: the isotope pattern of a formula (`iso-fit/1`), the charge deconvolution (`spec-deconv/1`), the
//! formulas of MS2 peaks (`ms2-annot/1`), glycan compositions (`glycan/1`) and the checks of a library query (`querychecks/1`). One JSON request in, the document of `mzlab-cli` and of the app
//! out. They share the element table, the isotope patterns and the JSON code, so they share a `.wasm`, fetched on the first of these requests (keys `isofit`,
//! `specdeconv`, `ms2annot`, `glycan`, `querychk` of the manifest). Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("spectrum/1");

/// `iso-fit/1` (or `iso-fit-batch/1`, the CSV table, the SVG figure) as text: `mzlab_core::isofit::fit_text`. A workbook is bytes: `iso_fit_bytes`.
#[wasm_bindgen]
pub fn iso_fit(request_json: &str) -> Result<String, JsValue> {
    mzlab_core::isofit::fit_text(request_json).map_err(|e| error_json(&e))
}

/// Synthetic centroids and optional profile for Replace. No observed arrays cross this bridge.
#[wasm_bindgen]
pub fn iso_simulate(request_json: &str) -> Result<String, JsValue> {
    mzlab_core::isosim::simulate_text(request_json).map_err(|e| error_json(&e))
}

/// Every format as bytes (`mzlab_core::isofit_json::fit_bytes`): the `.xlsx` workbook of `"format":"xlsx"`, the text formats as UTF-8.
#[wasm_bindgen]
pub fn iso_fit_bytes(request_json: &str) -> Result<Vec<u8>, JsValue> {
    mzlab_core::isofit_json::fit_bytes(request_json).map_err(|e| error_json(&e))
}

/// One high-resolution spectrum into isotope clusters with charge and neutral mass (`spec-deconv/1`, or its CSV table).
#[wasm_bindgen]
pub fn spec_deconv(request_json: &str) -> Result<String, JsValue> {
    mzlab_core::specdeconv::deconvolve_text(request_json).map_err(|e| error_json(&e))
}

/// The `ms2-annot/1` document of `request` (the JSON object the contract of `docs/agenti/ms2-annotate.md` names).
#[wasm_bindgen]
pub fn ms2_annotate(request: &str) -> Result<String, JsValue> {
    mzlab_core::composition::annot_route::route(request).map_err(|e| error_json(&e))
}

/// The `glycan/1` document of `request` (the JSON object `docs/agenti/glycan.md` names).
#[wasm_bindgen]
pub fn glycan(request: &str) -> Result<String, JsValue> {
    mzlab_core::glycan::route(request).map_err(|e| error_json(&e))
}

/// The `querychecks/1` document of `request` (the JSON object `docs/agenti/query-checks.md` names).
#[wasm_bindgen]
pub fn query_checks(request: &str) -> Result<String, JsValue> {
    mzlab_feat::interp::querychk_route::route(request).map_err(|e| error_json(&e))
}
