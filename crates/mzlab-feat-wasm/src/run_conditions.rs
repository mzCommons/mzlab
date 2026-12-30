//! `table.conditions` in the browser (`.wasm` `flowtab`): the `conditions/1` text and its sheet of `mzlab_feat::flow_conditions`, the functions `flow run` calls.

use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `conditions/1` text of `table.conditions` on `table` with an optional `samples/1` (empty = none): the bytes `flow run` writes.
#[wasm_bindgen]
pub fn flow_conditions(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::flow_conditions::conditions_text(&params, name, table, samples)
        .map_err(crate::js_err)
}

/// The sheet (CSV) of a `conditions/1` text.
#[wasm_bindgen]
pub fn flow_conditions_csv(report: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_conditions::conditions_csv(report).map_err(crate::js_err)
}
