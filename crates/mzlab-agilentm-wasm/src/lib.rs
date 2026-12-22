//! wasm-bindgen bridge of the Agilent method folders `*.m` outside any run (`mzlab_core::agilent::quant`): the `method/1` of the folder and the rows of its check against
//! the open run. A `.wasm` of its own: only these folders need an XML reader in the engine's worker, and they are rare. Fetched on the first folder
//! (`mzlab/web/rust-metodo.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "agilentm/1";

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

/// `method/1` of the folder `name`: `names` = the paths inside the folder, one per line, `lens` = the length of each file, `data` = the bytes of all of them one after the other.
#[wasm_bindgen]
pub fn agilent_m_metodo(name: &str, names: &str, lens: &[u32], data: &[u8]) -> String {
    let mut files = Vec::new();
    let mut at = 0usize;
    for (n, len) in names.split('\n').zip(lens) {
        let end = (at + *len as usize).min(data.len());
        files.push((n, &data[at..end]));
        at = end;
    }
    mzlab_core::agilent::quant::metodo_m(name, &files)
}

/// The rows of the check table for the folder `name` (its `method/1` from `agilent_m_metodo`) against the `method/1` of the open run:
/// `[{what, method, data, status}]`, as `mzlab-cli method check` writes them.
#[wasm_bindgen]
pub fn agilent_m_check(name: &str, m_doc: &str, run_doc: &str) -> Result<String, JsValue> {
    mzlab_core::agilent::quant::check::check_json(name, m_doc, run_doc)
        .map_err(|e| JsValue::from_str(&e.to_json()))
}
