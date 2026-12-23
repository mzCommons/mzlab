//! wasm-bindgen bridge of the lists of reference ions: `api/reflist` (`mzlab_core::reflist::route`) and `api/reflist_match` (`reflist::lookup::route`), which the app and
//! `mzlab-cli db ref-list` answer too. A `.wasm` of its own because the engine is at its size limit and few sessions use a list; fetched on the first request
//! (`mzlab/web/rust-lists.js`). Errors are JSON `{"error_key","params"}`.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "reflist/1";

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

/// `reflist/1`: a CSV of reference ions as items and line-numbered errors.
#[wasm_bindgen]
pub fn reflist_parse(req: &str) -> Result<String, JsValue> {
    mzlab_core::reflist::route(req).map_err(|e| JsValue::from_str(&e.to_json()))
}

/// `reflist-match/1`: the entries of a set of reference ions inside a window of an m/z.
#[wasm_bindgen]
pub fn reflist_match(req: &str) -> Result<String, JsValue> {
    mzlab_core::reflist::lookup::route(req).map_err(|e| JsValue::from_str(&e.to_json()))
}
