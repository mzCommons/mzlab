//! The figure of a fragmentation graph `msn-graph/1` as SVG or stand-alone HTML (`mzlab_feat::msnfigure`), the bytes `flow run` writes for `msn.figure@1`, and
//! the page of one feature (`feature-card/1`, `mzlab_feat::card`). Loaded by the pool of the Flow on the first `msn.figure` job and by the Card button of the Slots tab.
use mzlab_core::json::{parse, Value};
use wasm_bindgen::prelude::*;

use crate::js_err;

/// `msn.figure` in the browser: the figure of `graph` under the step's parameters (a JSON object, defaults merged: `format` svg|html, `view` tree|radial).
#[wasm_bindgen]
pub fn flow_figure(params_json: &str, graph: &[u8]) -> std::result::Result<String, JsValue> {
    let params = parse(params_json.as_bytes()).map_err(js_err)?;
    let text =
        |k: &str, d: &'static str| params.get(k).and_then(Value::str).unwrap_or(d).to_string();
    mzlab_feat::msnfigure::figure_text(graph, &text("format", "svg"), &text("view", "tree"))
        .map_err(js_err)
}

/// The `feature-card/1` page of one feature from the `feature-card-docs/1` of the `.wasm` `slots` (`table_card_docs`), its `row_traces/2` (absent: none), the
/// `feature-uv/1` answer of Show in the UV-Vis slot (absent: none), the user's `feature-decisions/1` drawn by `card_decisions` of `molkit` (absent: none), the
/// table's name, the SHA-256 of its bytes and the display version of the site's build (`MZLAB_BUILD`): the bytes of `mzlab-cli table card` and of the app's `feat/table` `card`.
#[wasm_bindgen]
pub fn card_page(
    docs: &str,
    traces: Option<String>,
    uv: Option<String>,
    decisions: Option<String>,
    table: &str,
    table_sha256: &str,
    build: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_feat::card::page(
        docs,
        traces.as_deref().unwrap_or(""),
        uv.as_deref().unwrap_or(""),
        decisions.as_deref().unwrap_or(""),
        table,
        table_sha256,
        build,
    )
    .map_err(js_err)
}
