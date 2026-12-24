//! `annot.level` and the revision of a library in the browser: the exports of the `attributio-all` .wasm that run the code of `flow run` and `flow report`.

use wasm_bindgen::prelude::*;

use crate::js_err;

/// `annot.level` in the browser: the text `flow run` writes (`mzlab_feat::flow_level::level_text_json`); an empty slice is a port not wired (the `candidates` port takes the `candidates/1` and the `screen/1`).
#[wasm_bindgen]
pub fn flow_level(
    params_json: &str,
    hits: &[u8],
    screen: &[u8],
    formulas: &[u8],
    standards: &[u8],
    spectra: &[u8],
) -> Result<String, JsValue> {
    mzlab_feat::flow_level::level_text_json(
        params_json,
        (hits, screen),
        (formulas, standards, spectra),
    )
    .map_err(js_err)
}

/// `library-revision/1` of a saved run and a new library: the text of `flow report --lib` (`mzlab_feat::flow_reports::search::revise_packed` says what `body` holds).
#[wasm_bindgen]
pub fn flow_library_revision(body: &[u8]) -> Result<String, JsValue> {
    mzlab_feat::flow_reports::search::revise_packed(body).map_err(js_err)
}

/// What the page must bring to `flow_library_revision` for the packed run (`mzlab_feat::flow_reports::search::needs_packed`).
#[wasm_bindgen]
pub fn flow_library_needs(body: &[u8]) -> Result<String, JsValue> {
    mzlab_feat::flow_reports::search::needs_packed(body).map_err(js_err)
}
