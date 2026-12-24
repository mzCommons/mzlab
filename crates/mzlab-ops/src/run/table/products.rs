//! The table of the transformation products (`tptab/1`) of a `.mzfeat`, plain and with the conditions of the samples: the route of the `.wasm` `table`, of the
//! app and of `mzlab-cli table products` (reached as `core::tp_table_json` and `core::tp_table_cond_json`).
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_feat::samples::Sample;
use mzlab_feat::table::Aligned;

use super::core::load;

/// The `tptab/1` of a table: the rows of the JSON list `rows_json` (indices of the table), or, empty, the rows of the view `tp/2`, with their numbers and the controls.
pub fn tp_table_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    rows_json: &str,
) -> Result<String> {
    let (t, mut s) = load(r, size, samples_json)?;
    let names = mzlab_feat::store::table_names(r, size)?;
    name_series(&mut s, &conditions(samples_json, &names)?);
    let rows = rows_of(rows_json)?;
    let changes = changes_of(r, size, &t)?;
    mzlab_feat::tp::table_json_with(&t, &s, rows.as_deref(), None, &changes)
}

/// The samples of `text` (`samples/1`) in the order of the files `names`, with their condition (`series`), which the samples of the table do not keep.
fn conditions(text: &str, names: &[String]) -> Result<Vec<mzlab_core::samples::Sample>> {
    let text = mzlab_core::samples::order_like(text, names)?;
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

/// `tp_table_json` with the conditions: `series_json` is the `samples/1` of the files and `infos_json` the list `[{"row","neutral_formula","ion_formula","ppm"}]` of
/// what the caller knows of the best hypothesis of each row. With fewer than two conditions the text is the one of `tp_table_json`; with more it carries `gruppi`.
pub fn tp_table_cond_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    rows_json: &str,
    series_json: &str,
    infos_json: &str,
) -> Result<String> {
    let (t, mut s) = load(r, size, samples_json)?;
    let rows = rows_of(rows_json)?;
    let names = mzlab_feat::store::table_names(r, size)?;
    let cs = conditions(series_json, &names)?;
    name_series(&mut s, &cs);
    let infos = mzlab_feat::tp::infos_from_json(infos_json)?;
    let changes = changes_of(r, size, &t)?;
    mzlab_feat::tp::table_json_with(&t, &s, rows.as_deref(), Some((&cs, &infos)), &changes)
}
