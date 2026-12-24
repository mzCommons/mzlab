//! `table.trend` in the browser (`.wasm` `flowtab`): the `trend/1` text of `mzlab_feat::flow_trend`, the function `flow run` calls.

use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `trend/1` text of `table.trend` on `table` with an optional `samples/1` and an optional `annot/1` (`levels`; empty = none): the bytes `flow run` writes.
#[wasm_bindgen]
pub fn flow_trend(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
    levels: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    let levels = (!levels.is_empty()).then_some(levels);
    mzlab_feat::flow_trend::trend_text(&params, name, table, samples, levels).map_err(crate::js_err)
}
