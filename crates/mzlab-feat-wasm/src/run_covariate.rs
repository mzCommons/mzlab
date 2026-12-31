//! `table.covariate` in the browser (`.wasm` `flowtab`): the `covariate/1` text of `mzlab_feat::flow_covariate` and its sheet, the functions `flow run` calls.

use mzlab_feat::flow_covariate::{covariate_csv, covariate_text};
use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `covariate/1` text of `table.covariate` on `table` with its `samples/1`: the bytes `flow run` writes.
#[wasm_bindgen]
pub fn flow_covariate(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    covariate_text(&params, name, table, samples).map_err(crate::js_err)
}

/// The sheet of a `covariate/1` report.
#[wasm_bindgen]
pub fn flow_covariate_sheet(report: &str) -> std::result::Result<String, JsValue> {
    covariate_csv(report).map_err(crate::js_err)
}
