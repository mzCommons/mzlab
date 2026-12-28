//! `tp.scheme` in the browser (`.wasm` `flowscheme`): the table and the figure of `mzlab_feat::flow_scheme`, the function `flow run` calls.

use mzlab_core::json::Out;
use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// `{"csv","svg","evidence"}` of `tp.scheme` on `tp` (the bytes of the `.mzfeat` of a `tp.link`), with an optional `rete/1` and `annot/1` (empty = none) and the transformation
/// table `rules` (`regole_tp/3`, the file the page holds) and the `grafo/1` of the parent (empty = its structure is not known). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_tp_scheme(
    params_json: &str,
    tp: &[u8],
    network: &[u8],
    levels: &[u8],
    rules: &[u8],
    structure: &[u8],
) -> std::result::Result<String, JsValue> {
    let given = |b: &[u8]| !b.is_empty();
    let params = json_params(params_json).map_err(crate::js_err)?;
    let made = mzlab_feat::flow_scheme::scheme_texts(
        &params,
        tp,
        Some(network).filter(|b| given(b)),
        Some(levels).filter(|b| given(b)),
        rules,
        Some(structure).filter(|b| given(b)),
    )
    .map_err(crate::js_err)?;
    let evidence = mzlab_feat::flow_scheme::evidence_json(tp).map_err(crate::js_err)?;
    let mut o = Out::default();
    o.raw("{\"csv\":")
        .str(&made.csv)
        .raw(",\"svg\":")
        .str(&made.svg)
        .raw(r#","evidence":"#)
        .str(&evidence)
        .raw("}");
    Ok(o.0)
}
