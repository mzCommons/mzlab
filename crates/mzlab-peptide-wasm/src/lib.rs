//! wasm-bindgen bridge of `ion peptide` (`mzlab_core::peptide::route`, docs/agenti/peptide.md) for the page: masses, isotopes and expected fragments of a peptide in ProForma;
//! and of `quant peptides` (`mzlab_core::peptide_panel::route`, docs/agenti/peptide-panel.md): the engine reads the traces of each run, this module measures them.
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

/// A peptide panel over several runs: `request` for the engine, `add` its answer for each run, then `answer` (`peptide-panel/1` or CSV).
#[wasm_bindgen]
pub struct PeptidePanel(mzlab_core::peptide_panel::route::Session);

#[wasm_bindgen]
impl PeptidePanel {
    /// `{"panel", "standards"?, "set"?, "format"?}`.
    #[wasm_bindgen(constructor)]
    pub fn new(req: &str) -> Result<PeptidePanel, JsValue> {
        let s = mzlab_core::peptide_panel::route::Session::new(req);
        s.map(PeptidePanel).map_err(|e| error_json(&e))
    }

    pub fn request(&self) -> String {
        self.0.request()
    }

    pub fn add(&mut self, file: &str, traces: &[u8]) -> Result<(), JsValue> {
        self.0.add(file, traces).map_err(|e| error_json(&e))
    }

    pub fn answer(&mut self) -> String {
        self.0.answer()
    }
}
