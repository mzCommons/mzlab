//! wasm-bindgen bridge of `quant peptides` (`mzlab_core::peptide_panel::route`, docs/agenti/peptide-panel.md) for the page: the engine reads the traces of each run
//! (`target_traces`), this module measures them. A `.wasm` of its own, fetched at the first `api/peptide_panel` (`rust-worker-lab.js`, op `lr_peptide_panel`).
//! `mzlab-cli` and the app give the same bytes. Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("peptide-panel/1");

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
