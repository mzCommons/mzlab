//! The exports `table_entry` (one entry of the list of feature tables, `tables/1`, the same bytes as `mzlab-cli flow tables`) and `table_tags` (the user tags of the rows) of the table bridge.

use js_sys::Function;
use wasm_bindgen::prelude::*;

use crate::{core, js_err, table_reader};

/// The `tables/1` entry of a table (`mzlab_feat::tables::entry`, what `mzlab-cli flow tables` lists): its facts from the meta, then the step that made it
/// when `made_json` (`{instance, step, status?, ms?, warnings?, final?}`) is not empty.
#[wasm_bindgen]
pub fn table_entry(
    table_read: Function,
    size: f64,
    name: &str,
    made_json: &str,
) -> std::result::Result<String, JsValue> {
    let made = if made_json.is_empty() {
        None
    } else {
        let v = mzlab_core::json::parse(made_json.as_bytes()).map_err(js_err)?;
        mzlab_feat::tables::Made::from_json(&v)
    };
    mzlab_feat::tables::entry(
        name,
        &mut table_reader(table_read),
        size as u64,
        made.as_ref(),
    )
    .map_err(js_err)
}

/// The `attrib/1` attribution table (`request`: `{op, decisions, identities, active, id, level, ...}`, `mzlab_feat::attrib::route`); the table is not changed.
#[wasm_bindgen]
pub fn table_attrib(
    table_read: Function,
    size: f64,
    samples_json: &str,
    request: &str,
) -> std::result::Result<String, JsValue> {
    core::attrib_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        request,
    )
    .map_err(js_err)
}

/// The `tags/1` after one edit of the user tags of the rows (`request`: `{doc, op, id, word, actor}`, `mzlab_feat::tags::route`); the table is read only to check the row.
#[wasm_bindgen]
pub fn table_tags(
    table_read: Function,
    size: f64,
    samples_json: &str,
    request: &str,
) -> std::result::Result<String, JsValue> {
    core::tags_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        request,
    )
    .map_err(js_err)
}

/// The mobility and the CCS of the rows (`request`: `mzlab_feat::row_mobility::route`): the ions to ask of each file, or the `row-mobility/1` of their answers.
#[wasm_bindgen]
pub fn table_mobility(
    table_read: Function,
    size: f64,
    samples_json: &str,
    request: &str,
) -> std::result::Result<String, JsValue> {
    core::mobility_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        request,
    )
    .map_err(js_err)
}
