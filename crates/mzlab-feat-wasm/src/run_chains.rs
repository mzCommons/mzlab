//! `tp.chains` in the browser (`.wasm` `flowtab`): the table of the products of a polymer of `mzlab_feat::tp_chains`, the function `flow run` calls.

use mzlab_core::json::Out;
use wasm_bindgen::prelude::*;

/// `{"csv","json"}` of `tp.chains` on the registry of `tp.generate`, the `union/1` of `features.union` and the CSV of `quant.targets`. Errors are JSON
/// `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_tp_chains(
    params_json: &str,
    hypotheses: &[u8],
    union: &[u8],
    areas: &[u8],
) -> std::result::Result<String, JsValue> {
    let made = mzlab_feat::tp_chains::chains_text(params_json, hypotheses, union, areas)
        .map_err(crate::js_err)?;
    let mut o = Out::default();
    o.raw("{\"csv\":")
        .str(&made.csv)
        .raw(",\"json\":")
        .str(&made.json)
        .raw("}");
    Ok(o.0)
}
