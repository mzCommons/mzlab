//! The methods of a finished run in the browser (`.wasm` `flowmethods`): the workbook of `flow report --sheet` and the JSON of `flow report --tables`
//! (`docs/agenti/methods-sheet.md`). Loaded by the page only when Export of a finished run opens.

use wasm_bindgen::prelude::*;

/// The `.xlsx` workbook of the methods and the results for `run`, a `run-report/2` text: `samples` is the `samples/1` of its files (empty when
/// the plan has none), `registry` the `step/1` descriptors of the steps the run used, which give every parameter its default and its unit, and
/// `products` the `tptab/1` of the run (empty when it found none), which adds the two sheets of the products and of their areas in time.
#[wasm_bindgen]
pub fn flow_methods_sheet(
    run: &[u8],
    samples: &[u8],
    registry: &[u8],
    products: &[u8],
) -> std::result::Result<Vec<u8>, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    let registry = (!registry.is_empty()).then_some(registry);
    let products = (!products.is_empty()).then_some(products);
    mzlab_feat::methods::sheets::methods_workbook(run, samples, registry, products)
        .map_err(crate::js_err)
}

/// The sheets of `flow_methods_sheet` as JSON (`methods-sheets/1`), for the table of the page.
#[wasm_bindgen]
pub fn flow_methods_tables(
    run: &[u8],
    samples: &[u8],
    registry: &[u8],
    products: &[u8],
) -> std::result::Result<String, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    let registry = (!registry.is_empty()).then_some(registry);
    let products = (!products.is_empty()).then_some(products);
    mzlab_feat::methods::sheets::methods_tables(run, samples, registry, products)
        .map_err(crate::js_err)
}

/// What a methods text of `run` may state (Markdown), the text of `flow report --facts`; `samples` is empty when the plan has none.
#[wasm_bindgen]
pub fn flow_methods_facts(run: &[u8], samples: &[u8]) -> std::result::Result<String, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::methods::check::facts(run, samples).map_err(crate::js_err)
}

/// The `methods-check/1` of the methods text `written` against `run`, the text of `flow report --check`.
#[wasm_bindgen]
pub fn flow_methods_check(
    run: &[u8],
    samples: &[u8],
    written: &str,
) -> std::result::Result<String, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::methods::check::check(run, samples, written).map_err(crate::js_err)
}
