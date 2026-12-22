//! The statistics steps of the Flow in the browser (`.wasm` `flowstat`): `table.stats`, `table.pca` and `table.kmd`, the texts of `mzlab_feat::flow_stat`, the functions `flow run` calls;
//! also the BP4NTA sheet of a run record (`bp4nta_sheet`, `mzlab_core::bp4nta`), small enough to share the module.
//! A module of its own (the PCA engine and Welch/ANOVA do not fit `flowtab`), loaded by the page only when one of these steps runs.

use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The `stat/1` text of `table.stats` on `table` (the bytes of a `.mzfeat`) under `samples` and the comparisons of `design`; `params_json` is the step's parameters merged with its defaults.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_stats(
    params_json: &str,
    table: &[u8],
    samples: &[u8],
    design: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::flow_stat::stats_text(&params, table, samples, design).map_err(crate::js_err)
}

/// The `warn.*` keys of a `stat/1` text of `flow_stats` (a JSON array), the ones `flow run` records for it.
#[wasm_bindgen]
pub fn flow_stats_warnings(text: &str) -> String {
    let keys = mzlab_feat::flow_stat::stats_warnings(text);
    format!(
        "[{}]",
        keys.iter()
            .map(|k| format!("\"{k}\""))
            .collect::<Vec<_>>()
            .join(",")
    )
}

/// The answer of the PCA engine for `table.pca` on `table` under the roles of `samples`. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_pca(
    params_json: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::flow_stat::pca_text(&params, table, samples).map_err(crate::js_err)
}

/// The Kendrick text of `table.kmd` on the rows of `table`. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_kmd(params_json: &str, table: &[u8]) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::flow_stat::kmd_text(&params, table).map_err(crate::js_err)
}

/// The BP4NTA sheet of a run (`bp4nta/1`, or its CSV with `csv`): `mzlab_core::bp4nta`, the bytes of `mzlab-cli flow bp4nta`. `pfas` and `notes` empty = not given.
#[wasm_bindgen]
pub fn bp4nta_sheet(
    record: &[u8],
    pfas: &[u8],
    notes: &[u8],
    min_fragments: u32,
    csv: bool,
) -> std::result::Result<String, JsValue> {
    use mzlab_core::bp4nta::{sheet_csv, sheet_text, Inputs};
    let i = Inputs {
        record,
        pfas: (!pfas.is_empty()).then_some(pfas),
        notes: (!notes.is_empty()).then_some(notes),
        min_fragments,
    };
    if csv { sheet_csv(&i) } else { sheet_text(&i) }.map_err(crate::js_err)
}

/// The `halogen/1` text of `table.halogen` on the rows of `table`. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_halogen(params_json: &str, table: &[u8]) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::halogen::halogen_text(&params, table).map_err(crate::js_err)
}

/// The `background/1` text of `table.background` on `table`, with an optional `samples/1` (empty = no blank rule), the bytes of `contaminanti.json` the site serves
/// and the optional spectrum evidence: the `candidates/1` of `table.match` and the `contaminants/1` set (both empty = none; one alone is an error);
/// `levels` is the optional `annot/1` of `annot.level` (empty = none). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_background(
    params_json: &str,
    table: &[u8],
    samples: &[u8],
    lists: &[u8],
    hits: &[u8],
    keys: &[u8],
    levels: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let ms2 = mzlab_feat::background::Ms2::of(hits, keys).map_err(crate::js_err)?;
    mzlab_feat::background::background_text_ms2(&params, table, samples, lists, ms2, levels)
        .map_err(crate::js_err)
}
