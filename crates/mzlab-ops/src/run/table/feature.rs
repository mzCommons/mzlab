//! The answers of one row of the table for the feature view: `row/2`, `feature-slots/1` and `kin-series/1`, read as the views of `core` read the table.
//! `row` and `slots` take the `ms2links/1` of `features.ms2_link` (empty: none), which adds the linked MS2 of the row (`mzlab_feat::ms2links::slot`).

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_feat::row;

use super::core::{load, load_with_recipe};

/// The `row/2` of the row with `id` (`error.rowNotFound` when the table has none); `links` is the `ms2links/1` of `features.ms2_link` (empty: none).
pub fn row_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    links: &str,
) -> Result<String> {
    let (t, s) = load(r, size, samples_json)?;
    row::row_with(&t, &s, id, links)
}

/// The `feature-slots/1` of the row with `id`: what fills each slot of the feature view (`output` names the table, empty for none; `links` is the
/// `ms2links/1` of `features.ms2_link`, `pillars` the `pillars/1` of `tp.pillars` and `semi` the CSV of `quant.semi_estimate`, each empty for none); the recipe of the table says the step of each source.
#[allow(clippy::too_many_arguments)]
pub fn slots_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    output: &str,
    links: &str,
    pillars: &str,
    semi: &str,
) -> Result<String> {
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    mzlab_feat::slots::slots_full(&t, &s, id, output, &recipe, links, pillars, semi)
}

/// The `kin-series/1` of the row with `id`: area and height per condition and time, normalised, with mean, SD and n (`output` names the table, empty for none).
pub fn kinetics_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    output: &str,
) -> Result<String> {
    let (t, mut s) = load(r, size, samples_json)?;
    super::condition::name(&mut s, samples_json)?;
    mzlab_feat::kin_series::kin_series(&t, &s, id, output)
}

/// The `feature-card-docs/1` of the row with `id`: the table's side of its card (slots, `row/2`, `kin-series/1`, the recipe and the files in the table's order);
/// `output` names the table, `links` is the `ms2links/1` of `features.ms2_link` (empty: none).
pub fn card_docs<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    output: &str,
    links: &str,
) -> Result<String> {
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    let slots = mzlab_feat::slots::slots_with(&t, &s, id, output, &recipe, links, "")?;
    let change = mzlab_feat::interp_read::changes(r, size, &[id])?;
    let row = row::row_with(&t, &s, id, links)?;
    let mut by = s.clone();
    super::condition::name(&mut by, samples_json)?;
    Ok(mzlab_feat::card::docs(
        &slots,
        change.first().map_or("", |c| c.1.as_str()),
        &row,
        &mzlab_feat::kin_series::kin_series(&t, &by, id, output)?,
        &recipe,
        &s,
    ))
}

/// The `feature-card/1` page of the row with `id` (the app and the CLI; the site draws the same `card_docs` with the `.wasm` `msngrafo`): `traces` is its
/// `row_traces/2` (empty: none), `uv` its `feature-uv/1` (empty: none), `decisions` the user's `feature-decisions/1` with its picture drawn
/// (`chem::card_draw::drawn`; empty: none) and `table_sha256` the SHA-256 of the table's bytes, which the caller holds; `build` is its display version (`cite::build_version`).
#[allow(clippy::too_many_arguments)]
pub fn card_html<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    output: &str,
    links: &str,
    traces: &str,
    uv: &str,
    decisions: &str,
    table_sha256: &str,
    build: &str,
) -> Result<String> {
    let docs = card_docs(r, size, samples_json, id, output, links)?;
    mzlab_feat::card::page(&docs, traces, uv, decisions, output, table_sha256, build)
}

/// The `tags/1` after one edit (`add`, `remove`, `undo`) or none (`list`) of the user tags of the rows: `request` is the JSON of `mzlab_feat::tags::route`.
/// The table is read only to check that the row exists; the `.mzfeat` is never changed.
pub fn tags_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    request: &str,
) -> Result<String> {
    let (t, _) = load(r, size, samples_json)?;
    mzlab_feat::tags::route(&t, request)
}

/// The mobility and the CCS of the rows (`request`: `mzlab_feat::row_mobility::route`): what to read in each file, or the `row-mobility/1` made from the
/// answers of the files. The `.mzfeat` is never changed.
pub fn mobility_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    request: &str,
) -> Result<String> {
    let (t, s) = load(r, size, samples_json)?;
    mzlab_feat::row_mobility::route(&t, &s, request)
}

/// The `attrib/1` of the table (`request`: `mzlab_feat::attrib::route`): the four views, the keys and the decisions of the run file. The `.mzfeat` is never changed.
pub fn attrib_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    request: &str,
) -> Result<String> {
    let (t, s) = load(r, size, samples_json)?;
    mzlab_feat::attrib::route(&t, &s, request)
}
