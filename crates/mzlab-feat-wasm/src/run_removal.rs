//! `table.removal` in the browser (`.wasm` `flowtab`): the `removal/1` text of `mzlab_feat::flow_removal` and its sheet, the functions `flow run` calls.

use mzlab_feat::flow_ms2::json_params;
use mzlab_feat::flow_removal::{removal_csv, removal_text};
use wasm_bindgen::prelude::*;

/// The `removal/1` text of `table.removal` on `table` with its `samples/1`: the bytes `flow run` writes.
#[wasm_bindgen]
pub fn flow_removal(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let quantity = params.iter().find(|(k, _)| k == "quantity");
    let quantity = quantity.and_then(|(_, v)| v.str()).unwrap_or("area");
    removal_text(name, table, samples, quantity).map_err(crate::js_err)
}

/// The sheet of a `removal/1` report.
#[wasm_bindgen]
pub fn flow_removal_sheet(report: &str) -> std::result::Result<String, JsValue> {
    removal_csv(report).map_err(crate::js_err)
}
