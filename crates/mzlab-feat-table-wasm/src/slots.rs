//! `feature-slots/1` (`mzlab_feat::slots`): per slot of the feature view its state, evidence, source and the step that fills it, and the table's side of the card,
//! the kinetics and the UV-Vis query of a row. The `.mzfeat` is read by offsets (`read(0, offset, length) -> Uint8Array`), the `samples/1` comes as JSON text.
use crate::{core, js_err, table_reader};
use js_sys::Function;
use wasm_bindgen::prelude::*;

/// The `kin-series/1` of the row with `id`; `output` names the table (empty: none).
#[wasm_bindgen]
pub fn table_kinetics(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
    output: &str,
) -> std::result::Result<String, JsValue> {
    core::kinetics_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
        output,
    )
    .map_err(js_err)
}

/// The `feature-slots/1` of the row with `id`; `output` names the table (empty: none); `links` is the `ms2links/1` of `features.ms2_link` and `pillars` the
/// `pillars/1` of `tp.pillars` and `semi` the CSV of `quant.semi_estimate` (absent: none).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn table_slots(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
    output: &str,
    links: Option<String>,
    pillars: Option<String>,
    semi: Option<String>,
) -> std::result::Result<String, JsValue> {
    core::slots_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
        output,
        links.as_deref().unwrap_or(""),
        pillars.as_deref().unwrap_or(""),
        semi.as_deref().unwrap_or(""),
    )
    .map_err(js_err)
}

/// The `feature-card-docs/1` of the row with `id`: the table's side of its card (slots, row, kinetics, recipe, files), drawn into the page by `card_page` of the
/// `.wasm` `msngrafo`; `output` names the table (empty: none), `links` is the `ms2links/1` (absent: none).
#[wasm_bindgen]
pub fn table_card_docs(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
    output: &str,
    links: Option<String>,
) -> std::result::Result<String, JsValue> {
    core::card_docs(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
        output,
        links.as_deref().unwrap_or(""),
    )
    .map_err(js_err)
}

/// The table's side of the UV-Vis slot of the row with `id` (`feature-uv-query`): handed to `item_pda_uv` of the engine with the DAD files.
#[wasm_bindgen]
pub fn table_uv_query(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
) -> std::result::Result<String, JsValue> {
    mzlab_ops::run::table::uv::uv_query_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
    )
    .map_err(js_err)
}
