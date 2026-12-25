//! `tp.pillars` in the browser (`.wasm` `flowtab`): the `pillars/1` text of `mzlab_feat::flow_pillars`, the function `flow run` calls.

use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `pillars/1` text of `tp.pillars` on `tp` (the bytes of the `.mzfeat` of a `tp.link`, named `name`) with an optional `samples/1` document (empty = none) and the
/// transformation table `rules` (`regole_tp/3`, the file the page holds). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_tp_pillars(
    params_json: &str,
    name: &str,
    tp: &[u8],
    samples: &[u8],
    rules: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    mzlab_feat::flow_pillars::pillars_text(&params, name, tp, samples, rules).map_err(crate::js_err)
}
