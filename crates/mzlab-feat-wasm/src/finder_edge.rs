//! The stateless functions of mzFinder on the identity of the ions (`identity_graph`, `origin_evidence`), a `.wasm` of its own (feature
//! `finder_edge`): the worker loads it only when the page asks for one of them. Errors are JavaScript `Error`s with the English text.

use mzlab_feat::legacy;
use wasm_bindgen::prelude::*;

fn user(e: String) -> JsValue {
    js_sys::Error::new(&e).into()
}

/// `api.identity_graph(payload)`.
#[wasm_bindgen]
pub fn finder_identity_graph(payload: &str) -> Result<String, JsValue> {
    legacy::identity_graph(payload).map_err(user)
}

/// `api.origin_evidence(payload)`: the evidence of the report «where does this ion come from?».
#[wasm_bindgen]
pub fn finder_origin_evidence(payload: &str) -> Result<String, JsValue> {
    legacy::edge::origin_evidence(payload).map_err(user)
}

/// The `listings` JSON of a raw `.mzsus` of the regulatory package (`Suspects::listings_json`), the same text as the native `mzlab-cli db normative listings`;
/// a file without the extension or a damaged one is an English `Error`. The lists are data downloaded on a click, never code.
#[wasm_bindgen]
pub fn normative_listings(raw: &[u8]) -> Result<String, JsValue> {
    let s = mzlab_feat::suspects::Suspects::open(raw)
        .map_err(|e| js_sys::Error::new(&format!("{e:?}")))?;
    s.listings_json()
        .ok_or_else(|| js_sys::Error::new("the file has no listings extension").into())
}
