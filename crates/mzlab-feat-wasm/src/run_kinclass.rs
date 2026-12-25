//! `table.kinetic_class` in the browser (`.wasm` `flowtab`): the `kinetic-class/1` text of `mzlab_feat::flow_kinetic_class`, the function `flow run` calls.

use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `kinetic-class/1` text of `table.kinetic_class` on `table` (the bytes of a `.mzfeat`, named `name`) with an optional `samples/1` document (empty = none). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_kinetic_class(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::flow_kinetic_class::kinetic_class_text(&params, name, table, samples)
        .map_err(crate::js_err)
}

/// The kinetic block of `table.kinetic_class` (`columns` on) as bytes (`KinBlock::to_bytes`); `flow_table_with_kin` of `flowtab` writes the table from it. Same arguments as `flow_kinetic_class`.
#[wasm_bindgen]
pub fn flow_kinetic_block(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<Vec<u8>, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::flow_kinetic_cols::kinetic_class_block(&params, name, table, samples)
        .map(|k| k.to_bytes())
        .map_err(crate::js_err)
}
