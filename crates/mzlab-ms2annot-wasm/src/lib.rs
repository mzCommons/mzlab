//! wasm-bindgen bridge of the formulas of MS2 peaks (`mzlab_core::composition::annot_route`, `ms2-annot/1`): the page sends one request object as JSON and gets the
//! document `mzlab-cli ms2 annotate` prints. A `.wasm` of its own, fetched on the first annotation (`mzlab/web/rust-ms2annot.js`). Errors are JSON
//! `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("ms2annot/1");

/// The `ms2-annot/1` document of `request` (the JSON object the contract of `docs/agenti/ms2-annotate.md` names).
#[wasm_bindgen]
pub fn ms2_annotate(request: &str) -> Result<String, JsValue> {
    mzlab_core::composition::annot_route::route(request)
        .map_err(|e| JsValue::from_str(&e.to_json()))
}
