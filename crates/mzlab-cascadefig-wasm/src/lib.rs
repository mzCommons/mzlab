//! wasm-bindgen bridge of the cascade figure: the SVG text of an `api/mapcascade&sampled=1` answer (`mzlab_core::mapcascade::figure_json`), the same bytes as the
//! app's op and `mzlab-cli trace cascade --figure`. The figure code stays out of the engine .wasm (a size limit); the page loads this module when the figure is
//! saved (`mzlab/web/rust-worker.js`). Errors are JSON `{"error_key", "params"}`.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("cascade-figure/1");

/// The `api/mapcascade` answer (JSON, asked with `sampled=1`) → the SVG text of the ridgeline.
#[wasm_bindgen]
pub fn cascade_figure(answer: &str) -> Result<String, JsValue> {
    mzlab_core::mapcascade::figure_json::from_answer(answer)
        .map_err(|e| JsValue::from_str(&e.to_json()))
}
