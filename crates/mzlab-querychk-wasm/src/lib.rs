//! wasm-bindgen bridge of the library query checks (`mzlab_feat::interp::querychk_route`, `querychecks/1`): the page sends one request object as JSON and gets the
//! document `mzlab-cli ms2 checks` prints. A `.wasm` of its own, fetched on the first check (`mzlab/web/rust-querychk.js`). Errors are JSON
//! `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("querychk/1");

/// The `querychecks/1` document of `request` (the JSON object `docs/agenti/query-checks.md` names).
#[wasm_bindgen]
pub fn query_checks(request: &str) -> Result<String, JsValue> {
    mzlab_feat::interp::querychk_route::route(request).map_err(|e| JsValue::from_str(&e.to_json()))
}
