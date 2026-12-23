//! wasm-bindgen bridge of the search box: the `search/1` route without the calculations (`mzlab_core::search_box::route_light`; a text with their shape gets `{"delegate":"calc"}`, a SMILES or a free adduct `{"delegate":"ion"}`, and the page asks that module).
//! A `.wasm` of its own because inside the engine it would push `mzlab-wasm` over its cap; fetched on the first `api/search` request
//! (`mzlab/web/rust-worker.js`). Errors are JSON `{"error_key", "params"}`.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "search/1";

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// The search/1 request (`{"text", "hr"?, "pol"?, "scans"?, "rt_range"?, "table"?, "contam"?, "names"?, "tol_*"?}`) → the search/1 answer.
#[wasm_bindgen]
pub fn search_box(req: &str) -> Result<String, JsValue> {
    mzlab_core::search_box::route_light(req).map_err(|e| JsValue::from_str(&e.to_json()))
}

/// `mz-match/1` (`api/ricerca`): what a number is compatible with, the numeric match the search box is built on (`mzlab_core::search`).
#[wasm_bindgen]
pub fn search_number(req: &str) -> Result<String, JsValue> {
    mzlab_core::search::match_number(req).map_err(|e| JsValue::from_str(&e.to_json()))
}
