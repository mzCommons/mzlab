//! wasm-bindgen bridge of `ion peptide` (`mzlab_core::peptide::route`, docs/agenti/peptide.md) for the page: masses, isotopes and expected fragments of a peptide in ProForma.
//! A `.wasm` of its own, fetched at the first `api/peptide` (`rust-worker.js`, op `lr_peptide`). `mzlab-cli` and the app give the same bytes. Errors are JSON
//! `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("peptide/1");

/// The `peptide/1` document (or the CSV of the fragments) of `{"seq", "z"?, "frag"?, "fz"?, "loss"?, "iso"?, "format"?}`.
#[wasm_bindgen]
pub fn peptide(req: &str) -> Result<String, JsValue> {
    mzlab_core::peptide::route::route_body(req).map_err(|e| error_json(&e))
}
