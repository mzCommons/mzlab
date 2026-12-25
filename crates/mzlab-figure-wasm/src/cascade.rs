//! The cascade figure: the SVG text of an `api/mapcascade&sampled=1` answer (`mzlab_core::mapcascade::figure_json`), the same bytes as the app's op and
//! `mzlab-cli trace cascade --figure`. The worker of the engine loads the module when the figure is saved (`mzlab/web/rust-worker.js`).
use wasm_bindgen::prelude::*;

/// The `api/mapcascade` answer (JSON, asked with `sampled=1`) → the SVG text of the ridgeline.
#[wasm_bindgen]
pub fn cascade_figure(answer: &str) -> Result<String, JsValue> {
    mzlab_core::mapcascade::figure_json::from_answer(answer)
        .map_err(|e| JsValue::from_str(&e.to_json()))
}
