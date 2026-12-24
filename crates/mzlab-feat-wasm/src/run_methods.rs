//! The methods of a finished run in the browser (`.wasm` `flowmethods`): the workbook of `flow report --sheet` and the JSON of `flow report --tables`
//! (`docs/agenti/methods-sheet.md`). Loaded by the page only when Export of a finished run opens.

use wasm_bindgen::prelude::*;

/// The `.xlsx` workbook of the methods for `run`, a `run-report/2` text: `samples` is the `samples/1` of its files (empty when the plan
/// has none) and `registry` the `step/1` descriptors of the steps the run used, which give every parameter its default and its unit.
#[wasm_bindgen]
pub fn flow_methods_sheet(
    run: &[u8],
    samples: &[u8],
    registry: &[u8],
) -> std::result::Result<Vec<u8>, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    let registry = (!registry.is_empty()).then_some(registry);
    mzlab_feat::methods::sheets::methods_workbook(run, samples, registry).map_err(crate::js_err)
}

/// The sheets of `flow_methods_sheet` as JSON (`methods-sheets/1`), for the table of the page.
#[wasm_bindgen]
pub fn flow_methods_tables(
    run: &[u8],
    samples: &[u8],
    registry: &[u8],
) -> std::result::Result<String, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    let registry = (!registry.is_empty()).then_some(registry);
    mzlab_feat::methods::sheets::methods_tables(run, samples, registry).map_err(crate::js_err)
}
