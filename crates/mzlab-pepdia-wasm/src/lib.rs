//! wasm-bindgen bridge of `quant dia` (`mzlab_core::pepdia::route`, docs/agenti/peptide-dia.md) for the page. A `.wasm` of its own, run by a worker of its own for
//! one extraction. `mzlab-cli` and the app give the same bytes. Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::pepdia::route::{extraction, Run};
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::Error;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("pepdia/1");

/// The answer over the `.mzidx` of the runs: `names`, their `sizes` in bytes and what reads them, `read(offset, length)`. `known` is the library or the
/// FASTA file called `name`. `step(done)` hears how far it is, from 0 to 1.
#[wasm_bindgen]
pub fn quant_dia(
    names: Vec<String>,
    sizes: Vec<f64>,
    reads: Vec<Function>,
    query: &str,
    name: &str,
    known: Vec<u8>,
    step: &Function,
) -> Result<String, JsValue> {
    let mut runs = vec![];
    for ((name, size), read) in names.into_iter().zip(sizes).zip(reads) {
        let index = Index::open(JsReader(read), size as u64).map_err(|e| error_json(&e))?;
        runs.push(Run {
            name,
            routes: Routes::new(index),
        });
    }
    if runs.is_empty() {
        return Err(error_json(&Error::new("err.pepdia.noDia")));
    }
    let known = Proteins {
        name,
        bytes: &known,
    };
    let mut told = |done: f64| {
        // a listener that fails does not stop the work
        let _ = step.call1(&JsValue::NULL, &done.into());
        true
    };
    extraction(&mut runs, &Query::parse(query), &known, 1, &mut told).map_err(|e| error_json(&e))
}

/// The CSV of an answer: `table` is `precursors`, `proteins`, `runs` or `library`.
#[wasm_bindgen]
pub fn dia_csv(answer: &str, table: &str) -> Result<String, JsValue> {
    mzlab_core::pepdia::table::csv(answer, table).map_err(|e| error_json(&e))
}
