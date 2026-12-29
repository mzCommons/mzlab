//! wasm-bindgen bridge of `search peptides` (`mzlab_core::pepsearch::route`, docs/agenti/peptide-search.md) for the page. A `.wasm` of its own, run by a worker of
//! its own (`mzlab/web/pepsearch-worker.js`) for one search. `mzlab-cli` and the app give the same bytes. Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::{Query, Routes};
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("pepsearch/1");

/// The answer over the `.mzidx` of `size` bytes read by `read(offset, length)`; `fasta` is the file called `name`. `step(done, all)` hears how many spectra
/// are done.
#[wasm_bindgen]
pub fn peptide_search(
    size: f64,
    read: Function,
    query: &str,
    name: &str,
    fasta: Vec<u8>,
    step: &Function,
) -> Result<String, JsValue> {
    let proteins = Proteins {
        name,
        bytes: &fasta,
    };
    let mut told = |done: usize, all: usize| {
        // a listener that fails does not stop the search
        let _ = step.call2(&JsValue::NULL, &(done as f64).into(), &(all as f64).into());
        true
    };
    Index::open(JsReader(read), size as u64)
        .and_then(|i| Routes::new(i).peptide_search(&Query::parse(query), &proteins, 1, &mut told))
        .map_err(|e| error_json(&e))
}

/// The CSV of an answer: `table` is `spectra` or `peptides`.
#[wasm_bindgen]
pub fn peptide_csv(answer: &str, table: &str) -> Result<String, JsValue> {
    mzlab_core::pepsearch::table::csv(answer, table).map_err(|e| error_json(&e))
}
