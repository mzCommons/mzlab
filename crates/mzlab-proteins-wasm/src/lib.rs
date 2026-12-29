//! wasm-bindgen bridge of `quant proteins` (`mzlab_core::proteins`, docs/agenti/proteins.md) for the page. A `.wasm` of its own, run by a worker of its own
//! (`mzlab/web/pepsearch-worker.js`) for one study. `mzlab-cli` and the app give the same bytes. Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::proteins::{table, Results, Study};
use mzlab_core::routes::{Query, Routes};
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("proteins/1");

/// The runs of a study, while they are added.
#[wasm_bindgen]
pub struct ProteinStudy(Study);

#[wasm_bindgen]
impl ProteinStudy {
    /// `fasta` is the file called `name`.
    #[wasm_bindgen(constructor)]
    pub fn new(query: &str, name: &str, fasta: Vec<u8>) -> Result<ProteinStudy, JsValue> {
        let proteins = Proteins {
            name,
            bytes: &fasta,
        };
        let study = Study::new(&Query::parse(query), &proteins);
        study.map(ProteinStudy).map_err(|e| error_json(&e))
    }

    /// One more run: the `.mzidx` of `size` bytes read by `read(offset, length)`. `step(done, all)` hears how many of its spectra are done.
    pub fn add(
        &mut self,
        name: &str,
        size: f64,
        read: Function,
        step: &Function,
    ) -> Result<(), JsValue> {
        let mut told = |done: usize, all: usize| {
            // a listener that fails does not stop the study
            let _ = step.call2(&JsValue::NULL, &(done as f64).into(), &(all as f64).into());
            true
        };
        Index::open(JsReader(read), size as u64)
            .and_then(|i| self.0.add(name, &mut Routes::new(i), 1, &mut told))
            .map_err(|e| error_json(&e))
    }

    pub fn finish(self) -> Result<ProteinResults, JsValue> {
        self.0
            .finish()
            .map(ProteinResults)
            .map_err(|e| error_json(&e))
    }
}

#[wasm_bindgen]
pub struct ProteinResults(Results);

#[wasm_bindgen]
impl ProteinResults {
    /// `protein-quant/1`.
    pub fn json(&self) -> String {
        self.0.json()
    }

    /// The exports go out a piece at a time, `take(bytes)`: they are some 13 MB for each run.
    pub fn mzid(&self, take: &Function) {
        self.0.mzid_to(&mut |t| give(take, t));
    }

    pub fn mztab(&self, take: &Function) {
        self.0.mztab_to(&mut |t| give(take, t));
    }
}

fn give(take: &Function, piece: &str) {
    let bytes = js_sys::Uint8Array::from(piece.as_bytes());
    let _ = take.call1(&JsValue::NULL, &bytes);
}

/// The CSV of an answer: `name` is `proteins` or `ions`.
#[wasm_bindgen]
pub fn protein_csv(answer: &str, name: &str) -> Result<String, JsValue> {
    table::csv(answer, name).map_err(|e| error_json(&e))
}
