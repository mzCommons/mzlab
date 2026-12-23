//! wasm-bindgen bridge of `estimate/1`: the detection parameters measured on several files put together (`mzlab_core::estimates::route`, `mzlab-cli estimate`).
//! A `.wasm` of its own because it is rare; `rust-worker.js` fetches it at the first `lr_estimate`. Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "estimate/1";

fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine, so the supervisor can keep it.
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

/// The detection parameters measured on several files put together, `estimate/1` (`mzlab_core::estimates::route`): `{"files": [...], "plan": ...}` in, JSON out.
#[wasm_bindgen]
pub fn estimate_set(body: &str) -> Result<String, JsValue> {
    mzlab_core::estimates::route(body).map_err(|e| error_json(&e))
}
