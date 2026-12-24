//! The steps of the bridge on any `ReadAt`, shared with the native example `table`, so the browser and the desktop write the same bytes.
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;
use mzlab_feat::export::{self, Ctx};
use mzlab_feat::export_ms;
use mzlab_feat::ms2spec;
use mzlab_feat::qc;
use mzlab_feat::report;
use mzlab_feat::row;
use mzlab_feat::samples::{self, Sample};
use mzlab_feat::store::read_table_from;
use mzlab_feat::tabcheck;
use mzlab_feat::table::Aligned;
use mzlab_feat::view::{self, View};

pub use super::feature::{
    attrib_json, card_docs, card_html, kinetics_json, mobility_json, row_json, slots_json,
    tags_json,
};

/// The table and the samples, put in the order of its files by name; the samples must be one per file.
pub(crate) fn load<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
) -> Result<(Aligned, Vec<Sample>)> {
    load_with_recipe(r, size, samples_json).map(|(t, s, _)| (t, s))
}

/// `load` and the recipe text of the table (empty when it holds none).
pub(crate) fn load_with_recipe<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
) -> Result<(Aligned, Vec<Sample>, String)> {
    let (t, meta) = read_table_from(r, size)?;
    let recipe = meta
        .get("recipe")
        .and_then(|v| v.str())
        .unwrap_or("")
        .to_string();
    let text =
        mzlab_core::samples::order_like(samples_json, &mzlab_feat::store::input_names(&meta))?;
    let s = samples::from_json(text.as_bytes())?;
    if s.len() != t.n_files {
        return Err(Error::new("error.badView"));
    }
    Ok((t, s, recipe))
}

/// The duplicate window of the rules in `spec` is in Da on a unit-resolution table (`dup_da`) and in ppm on the other (`dup_ppm`); the wrong one is `err.flow.param.axis`.
fn duplicate_axis(spec: &str, unit: bool) -> Result<()> {
    let Ok(v) = mzlab_core::json::parse(spec.as_bytes()) else {
        return Ok(());
    };
    let rules = v.get("filter").map_or(&[][..], |f| f.arr());
    for rule in rules
        .iter()
        .filter(|r| r.get("rule").and_then(|x| x.str()) == Some("duplicates"))
    {
        let (wrong, axis) = if unit { ("ppm", "Da") } else { ("from", "ppm") };
        if rule.get(wrong).is_some() {
            let param = if unit { "dup_ppm" } else { "dup_da" };
            return Err(Error::new("err.flow.param.axis")
                .with("param", param)
                .with("axis", axis));
        }
    }
    Ok(())
}

/// The view of the parameters `spec` (`{"normalize":..., "filter":[...]}`); an empty text is no view.
pub(crate) fn view_of(t: &Aligned, s: &[Sample], spec: &str) -> Result<Option<View>> {
    if spec.trim().is_empty() {
        return Ok(None);
    }
    view::from_spec(t, s, spec.as_bytes()).map(Some)
}

pub(super) fn ctx<'a>(
    t: &'a Aligned,
    s: &'a [Sample],
    v: Option<&'a View>,
    sha: &'a str,
    polarity: i32,
) -> Ctx<'a> {
    Ctx {
        table: t,
        samples: s,
        view: v,
        table_sha256: sha,
        polarity: if polarity < 0 { -1 } else { 1 },
    }
}

/// The view of a table (an empty `spec` keeps every row, areas as measured): `{"digest", "rows":[id of every row kept], "factors":[per file], "counts":{...}}`.
pub fn view_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
) -> Result<String> {
    let (_, meta) = read_table_from(r, size)?;
    let unit = meta
        .get("recipe")
        .and_then(|v| v.str())
        .is_some_and(mzlab_feat::recipe::is_unit_text);
    duplicate_axis(spec, unit)?;
    let (t, s) = load(r, size, samples_json)?;
    let spec = if spec.trim().is_empty() { "{}" } else { spec };
    let v = view::from_spec(&t, &s, spec.as_bytes())?;
    let mut o = Out::default();
    o.raw("{\"digest\":").str(&v.digest(&t)).raw(",\"rows\":[");
    for (i, &row) in v.rows.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .int(i64::from(t.id(row as usize)));
    }
    o.raw("],\"factors\":").floats(&v.factors);
    o.raw(",\"counts\":").raw(&v.counts_json()).raw("}");
    Ok(o.0)
}

/// `view_json` of a `table.filter` step: the same view with `"origin":{"table":<SHA-256 of the table>,"spec":<the rules>,"samples":<the samples>}` after it,
/// so that an export that reads the view finds the table in the run and writes the rows the view keeps, and any other step reads `table_of_view`.
pub fn view_json_origin<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
) -> Result<String> {
    let mut text = view_json(r, size, samples_json, spec)?;
    let sha = mzlab_core::budget::sha256_hex_at(r, size)?;
    text.pop();
    let mut o = Out::default();
    o.raw(&text).raw(",\"origin\":{\"table\":").str(&sha);
    o.raw(",\"spec\":").str(spec);
    o.raw(",\"samples\":").str(samples_json).raw("}}");
    Ok(o.0)
}

pub use mzlab_feat::view_table::{is_view, table_of_view, view_origin};

/// The `report/2` of a table under the view `spec` (empty = the whole table).
pub fn report_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
) -> Result<String> {
    let (t, s) = load(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    Ok(report::to_json(&t, &s, v.as_ref(), table_sha256))
}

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

/// The `samples/1` that `propose` makes from the names of the files: `{"files":[{"name":..,"sha256":..}, ...]}` (type, time, replicate and group are read from the names).
pub fn samples_json(files_json: &str) -> Result<String> {
    let v = mzlab_core::json::parse(files_json.as_bytes())?;
    let files: Vec<(String, String)> = v
        .get("files")
        .map(|a| a.arr())
        .unwrap_or_default()
        .iter()
        .map(|f| {
            (
                f.get("name")
                    .and_then(|x| x.str())
                    .unwrap_or("")
                    .to_string(),
                f.get("sha256")
                    .and_then(|x| x.str())
                    .unwrap_or("")
                    .to_string(),
            )
        })
        .collect();
    Ok(samples::to_json(&samples::propose(&files)))
}

/// The `qc/2` of a table under the view `spec` (empty = the whole table): per file the cells and the total, per condition the agreement of the replicates, the standard.
pub fn qc_json<R: ReadAt>(r: &mut R, size: u64, samples_json: &str, spec: &str) -> Result<String> {
    let (t, s) = load(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    Ok(qc::to_json(&t, &s, v.as_ref()))
}

/// The `tabcheck/1` of a table under the view `spec` (empty = the whole table): fifteen checks with value, threshold, flag, example rows and proof. `polarity` is the one the
/// table was made with; `options_json` is empty or `{"expected_polarity": 1|-1, "mz_tol_da": number}` (what the inspection of the files found, the m/z tolerance of the alignment; without it the recipe of the table says, so a unit-resolution table is read as one).
pub fn tabcheck_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    polarity: i32,
    options_json: &str,
) -> Result<String> {
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    let mut o = tabcheck::Options {
        polarity: if polarity < 0 { -1 } else { 1 },
        ..tabcheck::Options::of_recipe(&recipe)
    };
    if !options_json.trim().is_empty() {
        let j = mzlab_core::json::parse(options_json.as_bytes())?;
        o.expected_polarity =
            j.get("expected_polarity")
                .and_then(|x| x.f64())
                .map(|x| if x < 0.0 { -1 } else { 1 });
        if let Some(x) = j
            .get("mz_tol_da")
            .and_then(|x| x.f64())
            .filter(|x| x.is_finite() && *x > 0.0)
        {
            o.mz_tol_da = x;
        }
    }
    tabcheck::to_json(&t, &s, v.as_ref(), &o)
}

/// The `plausible/1` of a table (the values it shows: finite, in range, ppm of the identity columns); `options_json` is empty or the keys of `plausible::Limits::from_json`
/// (`mz_tol_da`, when given, is the alignment tolerance: 0.1 Da or more is unit resolution and the ppm error is not read; else the recipe of the table says).
pub fn plausible_json<R: ReadAt>(r: &mut R, size: u64, options_json: &str) -> Result<String> {
    let limits = mzlab_feat::plausible::Limits::from_json(options_json)?;
    let (t, meta) = read_table_from(r, size)?;
    let unit = meta
        .get("recipe")
        .and_then(|v| v.str())
        .is_some_and(mzlab_feat::recipe::is_unit_text);
    Ok(mzlab_feat::plausible::to_json(&t, unit, &limits))
}

/// A table file: `kind` is `full` (CSV full for mzmine), `full_mzmine` (the same with mzmine's words for the filled and targeted cells), `full_na` and `full_mzmine_na` (the same, `NA` for a cell the file did not measure), any of the four with the suffix `_fold` (adds the column `blank_fold`), `quant` (FBMN),
/// `csv_semicolon` (the sheet of features as text with `;`), `xlsx_rows` (the same sheet as JSON rows for the page to zip) `mztab` (mzTab-M 2.0) or `mztab_state` (the same with a state word per cell).
pub fn table_file<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
) -> Result<String> {
    let mut out = String::new();
    table_file_to(
        r,
        size,
        samples_json,
        spec,
        table_sha256,
        polarity,
        kind,
        &mut |p| out.push_str(p),
    )?;
    Ok(out)
}

/// `table_file` in pieces (about 64 KiB) through `emit`: no whole file in memory. An unknown `kind` is refused before anything is emitted.
#[allow(clippy::too_many_arguments)]
pub fn table_file_to<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    emit: &mut dyn FnMut(&str),
) -> Result<()> {
    let (t, s) = load(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    let c = ctx(&t, &s, v.as_ref(), table_sha256, polarity);
    // `_fold` and `_qc` after a CSV full kind add the opt-in `blank_fold` and QC RSD columns (`full_fold_qc` has both)
    let (rest, qc) = kind
        .strip_suffix("_qc")
        .map_or((kind, false), |b| (b, true));
    let (base, fold) = rest
        .strip_suffix("_fold")
        .map_or((rest, false), |b| (b, true));
    let full = match base {
        "full" => Some((false, false)),
        "full_mzmine" => Some((true, false)),
        "full_na" => Some((false, true)),
        "full_mzmine_na" => Some((true, true)),
        _ => None,
    };
    if let Some((mzmine, na)) = full.filter(|_| fold || qc) {
        export::csv_full_cols_to(&c, mzmine, na, (fold, qc), emit);
        return Ok(());
    }
    match kind {
        "full" => export::csv_full_to(&c, false, emit),
        "full_mzmine" => export::csv_full_to(&c, true, emit),
        "full_na" => export::csv_full_na_to(&c, false, emit),
        "full_mzmine_na" => export::csv_full_na_to(&c, true, emit),
        "quant" => export::quant_to(&c, emit),
        "csv_semicolon" => export::csv_semicolon_to(&c, emit),
        "xlsx_rows" => export::xlsx_rows_to(&c, emit),
        "xlsx_rows_qc" => export::xlsx_rows_qc_to(&c, emit),
        "mztab" => mzlab_feat::export_mztab::mztab_to(&c, false, emit),
        "mztab_state" => mzlab_feat::export_mztab::mztab_to(&c, true, emit),
        _ => return Err(Error::new("error.badView")),
    }
    Ok(())
}

/// An MS2 file: `kind` is `mgf` (FBMN), `mgf_unit` (the same with the note of unit resolution; there is no `sirius` version) or `sirius` (`.ms`). `open(k)` gives the index of file `k`, which holds the best MS2 of some rows.
#[allow(clippy::too_many_arguments)]
pub fn ms2_file<R: ReadAt, I: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    open: impl FnMut(usize) -> Result<Index<I>>,
) -> Result<String> {
    let mut out = String::new();
    ms2_file_to(
        r,
        size,
        samples_json,
        spec,
        table_sha256,
        polarity,
        kind,
        open,
        &mut |p| out.push_str(p),
    )?;
    Ok(out)
}

/// `ms2_file` in pieces through `emit`. The background note goes into the first piece, which always holds the whole `#` header.
#[allow(clippy::too_many_arguments)]
pub fn ms2_file_to<R: ReadAt, I: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    open: impl FnMut(usize) -> Result<Index<I>>,
    emit: &mut dyn FnMut(&str),
) -> Result<()> {
    let (t, s) = load(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    let c = ctx(&t, &s, v.as_ref(), table_sha256, polarity);
    let (opts, blanks) = ms2_options(spec, kind, &s);
    let (sp, info) = ms2spec::spectra_with(&c, &mut { open }, &opts, &blanks)?;
    let mut first = !info.bg.is_empty() || info.coisolated > 0;
    let mut put = |p: &str| {
        if first {
            first = false;
            emit(&ms2_note(p.to_string(), &info));
        } else {
            emit(p);
        }
    };
    match kind {
        "mgf" => export_ms::mgf_to(&c, &sp, &mut put),
        "mgf_unit" => export_ms::mgf_unit_to(&c, &sp, &mut put),
        // the query of a library search (`rows_mgf`)
        "rows" | "rows_unit" => export_ms::rows_to(&c, &sp, kind == "rows_unit", &mut put),
        "sirius" => export_ms::sirius_to(&c, &sp, &mut put),
        _ => return Err(Error::new("error.badView")),
    }
    Ok(())
}

/// The choices of the spectrum from the keys `ms2_spectrum` (`best`, `consensus`) and `ms2_background` of the view spec, and the files with the role blank.
pub(super) fn ms2_options(
    spec: &str,
    kind: &str,
    samples: &[Sample],
) -> (ms2spec::SpecOpts, Vec<usize>) {
    let v = mzlab_core::json::parse(spec.as_bytes()).ok();
    let get = |k: &str| v.as_ref().and_then(|v| v.get(k));
    let opts = ms2spec::SpecOpts {
        consensus: get("ms2_spectrum").and_then(|x| x.str()) == Some("consensus"),
        background: get("ms2_background").and_then(|x| x.bool()) == Some(true),
        unit: kind.ends_with("_unit"),
    };
    let blanks = (0..samples.len())
        .filter(|&k| samples[k].kind == "blank")
        .collect();
    (opts, blanks)
}

/// The `#` lines after the header of the file: the rows left out because their scans isolated a neighbour, and what the background step did.
fn ms2_note(text: String, info: &ms2spec::SpecInfo) -> String {
    let mut note = String::new();
    if info.coisolated > 0 {
        note = format!(
            "# MS2 of a co-isolated ion, not written: {} rows\n",
            info.coisolated
        );
    }
    if !info.bg.is_empty() {
        let lost: u32 = info.lost.iter().sum();
        note.push_str(&format!(
            "# MS2 background: {}, {} peaks removed\n",
            info.bg, lost
        ));
    }
    if note.is_empty() {
        return text;
    }
    let at = text
        .split_inclusive('\n')
        .take_while(|l| l.starts_with('#'))
        .map(str::len)
        .sum();
    let mut out = text;
    out.insert_str(at, &note);
    out
}

/// The `row_traces/2` of the row with `id`, read from the index of every file (`open(k)`), within `ppm` of its m/z (positive ppm, negative Da, 0 = the window of the table: `row::look`).
pub fn row_traces_json<R: ReadAt, I: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
    ppm: f64,
    open: impl FnMut(usize) -> Result<Index<I>>,
) -> Result<String> {
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    row::traces(&t, &s, id, open, row::look(&recipe, ppm))
}

/// The `row_traces_set/1` file of the rows `ids` (empty: all), from the index of every file (`open(k)`), opened once; it records the SHA-256 of the table.
pub fn row_traces_set_text<R: ReadAt, I: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    ids: &[u32],
    ppm: f64,
    open: impl FnMut(usize) -> Result<Index<I>>,
) -> Result<String> {
    let sha = mzlab_core::budget::sha256_hex_at(r, size)?;
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    mzlab_feat::rowset::traces_set(&t, &s, ids, &sha, open, row::look(&recipe, ppm))
}

/// `row_traces_plan/1`: what `row_traces_set_text` would write, from the table alone (`table row --traces --dry-run`); `files` are the indexes as the caller found them.
pub fn row_traces_plan_text<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    ids: &[u32],
    ppm: f64,
    files: &[mzlab_feat::rowset::IndexAt],
) -> Result<String> {
    let sha = mzlab_core::budget::sha256_hex_at(r, size)?;
    let (t, s, recipe) = load_with_recipe(r, size, samples_json)?;
    mzlab_feat::rowset::plan(&t, &s, ids, &sha, files, row::look(&recipe, ppm))
}

/// `samples/1`: `op` is `propose`, `validate`, `per_tp`, `canonical` or `digest` (`mzlab_core::samples::route_finder`: the rest is over the cap of this .wasm, `rotte` serves it).
pub fn samples_route(op: &str, input: &str) -> Result<String> {
    mzlab_core::samples::route_finder(op, input)
}
