//! The table of the transformation products (`tptab/1`) of a `.mzfeat`, plain and with the conditions of the samples: the route of the `.wasm` `table`, of the
//! app and of `mzlab-cli table products` (reached as `core::tp_table_json` and `core::tp_table_cond_json`).
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_feat::samples::Sample;
use mzlab_feat::table::Aligned;

use super::core::{load, load_with_recipe};

/// The `tptab/1` of a table: the rows of the JSON list `rows_json` (indices of the table), or, empty, the rows of the view `tp/2`, with their numbers and the controls.
/// The series come from `samples_json` too, so the page, the app and the CLI give one text for one table.
pub fn tp_table_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    rows_json: &str,
) -> Result<String> {
    text(r, size, samples_json, rows_json, samples_json, &[])
}

/// The samples of `text` (`samples/1`) in the order of the table inputs, with their condition (`series`), which the samples of the table do not keep.
fn conditions(
    text: &str,
    meta: &mzlab_core::json::Value,
) -> Result<Vec<mzlab_core::samples::Sample>> {
    let text = super::pol::ordered(text, meta)?;
    mzlab_core::samples::from_json(text.as_bytes())
}

/// The condition of each treated file in `group`: the time of the maximum of a product is read in each condition alone.
fn name_series(s: &mut [Sample], cs: &[mzlab_core::samples::Sample]) {
    for (x, c) in s.iter_mut().zip(cs).filter(|(x, _)| x.kind == "sample") {
        x.group.clone_from(&c.series);
    }
}

/// The rows of the JSON list `rows_json`; `None` for an empty text.
fn rows_of(rows_json: &str) -> Result<Option<Vec<usize>>> {
    if rows_json.trim().is_empty() {
        return Ok(None);
    }
    let v = mzlab_core::json::parse(rows_json.as_bytes())?;
    let rows = v.arr().iter().filter_map(|x| x.f64());
    Ok(Some(rows.map(|x| x as usize).collect()))
}

/// The modification of every row of the block `interp/1` of the table (none without the block).
fn changes_of<R: ReadAt>(r: &mut R, size: u64, t: &Aligned) -> Result<Vec<(u32, String)>> {
    let ids: Vec<u32> = (0..t.len()).map(|k| t.id(k)).collect();
    mzlab_feat::interp_read::changes(r, size, &ids)
}

/// `tp_table_json` with the conditions apart: `series_json` is the `samples/1` of the files and `infos_json` the list `[{"row","neutral_formula","ion_formula","ppm"}]` of
/// what the caller knows of the best hypothesis of each row. With two or more conditions the text carries `groups`.
pub fn tp_table_cond_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    rows_json: &str,
    series_json: &str,
    infos_json: &str,
) -> Result<String> {
    let infos = mzlab_feat::tp::infos_from_json(infos_json)?;
    text(r, size, samples_json, rows_json, series_json, &infos)
}

fn text<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    rows_json: &str,
    series_json: &str,
    infos: &[mzlab_feat::tp::RowInfo],
) -> Result<String> {
    let (t, mut s) = load(r, size, samples_json)?;
    let rows = rows_of(rows_json)?;
    let meta = mzlab_feat::store::table_meta(r, size)?;
    let cs = conditions(series_json, &meta)?;
    name_series(&mut s, &cs);
    let changes = changes_of(r, size, &t)?;
    mzlab_feat::tp::table_json_with(&t, &s, rows.as_deref(), Some((&cs, infos)), &changes)
}

/// The `row-evidence/1` of a table: the products, the library matches and the formulas of the rows joined by id, or the shortlist with the rows it leaves out.
/// `asked_json` is the request of `mzlab_feat::row_evidence::Asked::from_json`; it carries the `candidates/1` and `formulas/1` documents of the run.
pub fn row_evidence_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    asked_json: &str,
) -> Result<String> {
    use mzlab_feat::row_evidence::{to_json, Asked, Table};
    let asked = Asked::from_json(asked_json)?;
    let (t, mut s, recipe) = load_with_recipe(r, size, samples_json)?;
    let rows = asked.rows(&t)?;
    let meta = mzlab_feat::store::table_meta(r, size)?;
    let cs = conditions(samples_json, &meta)?;
    name_series(&mut s, &cs);
    let changes = changes_of(r, size, &t)?;
    let products =
        mzlab_feat::tp::table_json_with(&t, &s, Some(&rows), Some((&cs, &[])), &changes)?;
    let table = Table {
        products: &mzlab_core::json::parse(products.as_bytes())?,
        parent_ion: mzlab_feat::interp_read::parent_ion(r, size)?,
        mz_tol_da: mzlab_feat::tabcheck::Options::of_recipe(&recipe).mz_tol_da,
    };
    to_json(&table, &asked)
}
