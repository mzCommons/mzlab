//! What a table file is written with, one rule for `flow run` and the browser: the polarity and the recipe of the table when it has one, else the sign of the
//! polarities of the files of its lineage, positive when neither says.
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;
#[path = "sample_keys.rs"]
mod sample_keys;
use mzlab_feat::facts::file_facts;
use mzlab_feat::store::read_table_from;
use mzlab_feat::tables::recipe_polarity;
pub(super) use sample_keys::ordered;

/// `-1` or `1`; `indexes` are the `.mzidx` of the files the table was made from (none when they are not at hand).
pub fn of_table<R: ReadAt, I: ReadAt>(r: &mut R, size: u64, indexes: &[Index<I>]) -> Result<i32> {
    let (_, meta) = read_table_from(r, size)?;
    let recipe = meta.get("recipe").and_then(|v| v.str()).unwrap_or("");
    match recipe_polarity(recipe) {
        0 => {}
        p => return Ok(p),
    }
    let sum: i64 = indexes
        .iter()
        .map(|ix| i64::from(file_facts(ix).polarity))
        .sum();
    Ok(if sum < 0 { -1 } else { 1 })
}

/// The sign of the polarities of the files as the table records them (meta `columns`); `None` when they do not say or are tied. For a reader that
/// has no index yet: a table detected without a polarity (the map's feature table) says it nowhere else.
pub fn of_columns(meta: &Value) -> Option<i8> {
    let sum: f64 = (meta.get("columns").map_or(&[][..], Value::arr).iter())
        .filter_map(|c| c.get("polarity").and_then(Value::f64))
        .sum();
    (sum != 0.0).then(|| if sum < 0.0 { -1 } else { 1 })
}

/// Order sample metadata by the inputs recorded in the table header.
pub fn samples_like<R: ReadAt>(r: &mut R, size: u64, bytes: &[u8]) -> Result<String> {
    let meta = mzlab_feat::store::table_meta(r, size)?;
    ordered(&String::from_utf8_lossy(bytes), &meta)
}
