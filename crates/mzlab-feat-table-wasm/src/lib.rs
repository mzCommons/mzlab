//! wasm-bindgen bridge of the table of `mzlab-feat`: the view (normalisation and filters), the report and the files that leave the table (CSV full,
//! FBMN quantification table, MGF, SIRIUS `.ms`). A `.wasm` of its own, so the engine of the pipeline (`mzlab-feat-wasm`) does not carry it: the page loads
//! it when a table is shown or exported. The `.mzfeat` is read by offsets (`read(0, offset, length) -> Uint8Array`), the `samples/1` and the parameters of the view
//! come as JSON text, the `.mzidx` of the files (only for MGF and `.ms`) as `read(k, offset, length)`. Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use js_sys::Function;
use mzlab_core::error::Error;
use mzlab_core::idxread::Index;
use mzlab_feat::export_mztab_evidence::Files;
use mzlab_feat::flow_export_annot::unpack;
use mzlab_ops::run::table::mztab::mztab_file_to;
use wasm_bindgen::prelude::*;

mod diff;
mod entry;
mod iso;
mod jsread;
pub(crate) use jsread::{index_opener, table_reader, JsReader, JsSink};
// plain-Rust modules live in `mzlab-ops`; re-exported under their old paths
pub use mzlab_ops::run::table::{core, filterspec, pol, rows_mgf, sink};

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "mzfeat-table/1";

pub(crate) fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    format!("{BRIDGE} feat={}", mzlab_feat::FEAT_VERSION)
}

/// Version of the crate `mzlab-feat` inside this `.wasm` (`x.y.z`).
#[wasm_bindgen]
pub fn crate_version() -> String {
    mzlab_feat::CRATE_VERSION.to_string()
}

/// The view of a table: `{"digest", "rows":[id of every row kept], "factors":[per file], "counts":{...}}`.
#[wasm_bindgen]
pub fn table_view(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
) -> std::result::Result<String, JsValue> {
    core::view_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        spec,
    )
    .map_err(js_err)
}

/// The `report/2` of a table under the view `spec` (empty = the whole table).
#[wasm_bindgen]
pub fn table_report(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
) -> std::result::Result<String, JsValue> {
    core::report_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        spec,
        table_sha256,
    )
    .map_err(js_err)
}

/// The `tptab/1` of a table: the rows of the JSON list `rows_json` (indices of the table), or, empty, the rows of the view `tp/2`; areas, t0 and blank.
#[wasm_bindgen]
pub fn tp_table(
    table_read: Function,
    size: f64,
    samples_json: &str,
    rows_json: &str,
) -> std::result::Result<String, JsValue> {
    core::tp_table_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        rows_json,
    )
    .map_err(js_err)
}

/// The network of the products (`rete/1`): `table_read` is the `.mzfeat` with the block `tp/2` (`size` bytes), `interp_read` the one with the block `interp/1`
/// (`interp_size` bytes; the same file when it carries both), `samples_json` the `samples/1` of the series ("" = no time course) and `rules` the table
/// of transformations (`regole_tp`).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn rete_build(
    table_read: Function,
    size: f64,
    interp_read: Function,
    interp_size: f64,
    samples_json: &str,
    rules: &[u8],
    ppm: f64,
    min_fragments: u32,
) -> std::result::Result<String, JsValue> {
    let params = mzlab_feat::network::NetworkParams {
        ppm,
        min_fragments: min_fragments as usize,
    };
    mzlab_feat::network::network_text(
        (&mut table_reader(table_read), size as u64),
        (&mut table_reader(interp_read), interp_size as u64),
        samples_json,
        rules,
        &params,
    )
    .map_err(js_err)
}

/// The `samples/1` proposed from the names of the files (`{"files":[{"name","sha256"}]}`).
#[wasm_bindgen]
pub fn table_samples(files_json: &str) -> std::result::Result<String, JsValue> {
    core::samples_json(files_json).map_err(js_err)
}

/// The `qc/2` of a table under the view `spec` (empty = the whole table).
#[wasm_bindgen]
pub fn table_qc(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
) -> std::result::Result<String, JsValue> {
    core::qc_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        spec,
    )
    .map_err(js_err)
}

/// The `plausible/1` of a table; `options_json` is empty or `{"mz_tol_da","mz_min","mz_max","rt_max","width_max","ppm_max"}` (see `core::plausible_json`).
#[wasm_bindgen]
pub fn table_plausible(
    table_read: Function,
    size: f64,
    options_json: &str,
) -> std::result::Result<String, JsValue> {
    core::plausible_json(&mut table_reader(table_read), size as u64, options_json).map_err(js_err)
}

/// The `tabcheck/1` of a table under the view `spec` (empty = the whole table); see `core::tabcheck_json` for `polarity` and `options_json`.
#[wasm_bindgen]
pub fn table_check(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
    polarity: i32,
    options_json: &str,
) -> std::result::Result<String, JsValue> {
    core::tabcheck_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        spec,
        polarity,
        options_json,
    )
    .map_err(js_err)
}

/// A table file written to `write(offset, bytes)` in pieces: `kind` is `full`, `full_mzmine`, `full_na`, `full_mzmine_na`, `quant`, `csv_semicolon`, `xlsx_rows`, `xlsx_rows_qc`, `mztab` or `mztab_state` (see `core::table_file_to`); answers `{"bytes","sha256"}`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn export_table(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    write: Function,
) -> std::result::Result<String, JsValue> {
    sink::write_to_sink(&mut JsSink(write), |emit| {
        core::table_file_to(
            &mut table_reader(table_read),
            size as u64,
            samples_json,
            spec,
            table_sha256,
            polarity,
            kind,
            emit,
        )
    })
    .map_err(js_err)
}

/// A table file as `export_table` (same sink and answer), written in the polarity the table and the files of its lineage give (`pol::of_table`), the one `flow run` uses; the view is the whole table,
/// or, when `view_json` is the text `table_view_auto` made, the rows it keeps (its table must be this one: `err.flow.export.view` otherwise).
/// The `.mzidx` of the files are read as `index_read(k, offset, length)`, `index_sizes[k]` bytes each (none when they are not at hand).
/// `manifest` and `blob` (`flow_export_annot::unpack`; an empty `manifest` is no file) are the levels and the library candidates of an mzTab-M, ports `annot` and `candidates`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn export_table_auto(
    table_read: Function,
    size: f64,
    samples_json: &str,
    table_sha256: &str,
    kind: &str,
    view_json: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
    manifest: &str,
    blob: &[u8],
    write: Function,
) -> std::result::Result<String, JsValue> {
    let spec = if view_json.trim().is_empty() {
        String::new()
    } else {
        let (sha, spec) = core::view_origin(view_json).map_err(js_err)?;
        if sha != table_sha256 {
            return Err(js_err(mzlab_core::error::Error::new(
                "err.flow.export.view",
            )));
        }
        spec
    };
    let mut ix = Vec::new();
    for (k, s) in index_sizes.iter().enumerate() {
        if let Ok(i) = Index::open(
            JsReader {
                read: index_read.clone(),
                k: k as u32,
            },
            *s as u64,
        ) {
            ix.push(i);
        }
    }
    let pol =
        pol::of_table(&mut table_reader(table_read.clone()), size as u64, &ix).map_err(js_err)?;
    let files = if manifest.is_empty() {
        Vec::new()
    } else {
        unpack(manifest, blob).map_err(js_err)?
    };
    let of = |port: &str| -> Vec<&[u8]> {
        let mine = files.iter().filter(|f| f.0 == port);
        mine.map(|f| f.2).collect()
    };
    let hits = of("candidates");
    let evidence = Files {
        annot: of("annot").first().copied(),
        candidates: &hits,
    };
    sink::write_to_sink(&mut JsSink(write), |emit| {
        let (r, size) = (&mut table_reader(table_read), size as u64);
        let sha = table_sha256;
        if files.is_empty() {
            core::table_file_to(r, size, samples_json, &spec, sha, pol, kind, emit)
        } else {
            mztab_file_to(
                r,
                size,
                samples_json,
                &spec,
                sha,
                pol,
                kind,
                &evidence,
                emit,
            )
        }
    })
    .map_err(js_err)
}

/// The `view/1` of the whole table under the rules a `table.filter` step spells in `params_json` (`filterspec::spec_from_json`), the one `flow run` writes; `samples_json` may be `samples/1`.
#[wasm_bindgen]
pub fn table_view_auto(
    table_read: Function,
    size: f64,
    samples_json: &str,
    params_json: &str,
) -> std::result::Result<String, JsValue> {
    let samples_json = pol::samples_like(
        &mut table_reader(table_read.clone()),
        size as u64,
        samples_json.as_bytes(),
    )
    .map_err(js_err)?;
    let spec = filterspec::spec_from_json_with_samples(params_json, samples_json.as_bytes())
        .map_err(js_err)?;
    core::view_json_origin(
        &mut table_reader(table_read),
        size as u64,
        &samples_json,
        &spec,
    )
    .map_err(js_err)
}

/// The `.mzfeat` a `table.filter` view stands for (`mzlab_feat::view_table::table_of_view`, what `flow run` gives a step that reads a table from a view), made from the
/// `.mzfeat` the view names (`table_read(k, offset, length)`, `size` bytes).
#[wasm_bindgen]
pub fn flow_table_of_view(
    table_read: Function,
    size: f64,
    view: &str,
) -> std::result::Result<Vec<u8>, JsValue> {
    mzlab_feat::view_table::table_of_view_from(&mut table_reader(table_read), size as u64, view)
        .map_err(js_err)
}

/// An MS2 file written to `write(offset, bytes)` in pieces (answers `{"bytes","sha256"}`): `kind` is `mgf` (FBMN) or `sirius` (`.ms`). The spectra are read from the `.mzidx` of the file that holds the best MS2 of each row
/// (`index_read(k, offset, length)`, `index_sizes[k]` bytes).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn export_ms2(
    table_read: Function,
    size: f64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
    write: Function,
) -> std::result::Result<String, JsValue> {
    let open = index_opener(&index_read, &index_sizes, "error.badIndex");
    sink::write_to_sink(&mut JsSink(write), |emit| {
        core::ms2_file_to(
            &mut table_reader(table_read),
            size as u64,
            samples_json,
            spec,
            table_sha256,
            polarity,
            kind,
            open,
            emit,
        )
    })
    .map_err(js_err)
}

/// The query of `table.match`: the MGF of the rows of the table that have an MS2 spectrum, the id of the row as the accession (`rows_mgf::rows_mgf`, the one `flow run` calls). `params_json` is the object of
/// the resolved parameters of the step (`ms2_spectrum`, `ms2_background`); the `.mzidx` of the files are read as in `export_ms2`. A missing index is `err.flow.tablematch.files`.
#[wasm_bindgen]
pub fn table_match_rows(
    table_read: Function,
    size: f64,
    samples_json: &str,
    params_json: &str,
    table_sha256: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
) -> std::result::Result<String, JsValue> {
    let params = match mzlab_core::json::parse(params_json.as_bytes()).map_err(js_err)? {
        mzlab_core::json::Value::Obj(o) => o,
        _ => Vec::new(),
    };
    let open = index_opener(&index_read, &index_sizes, "err.flow.tablematch.files");
    rows_mgf::rows_mgf(
        &mut table_reader(table_read),
        size as u64,
        samples_json.as_bytes(),
        &params,
        table_sha256,
        open,
    )
    .map_err(js_err)
}

/// The `polpair/1` of two `.mzfeat` of the same files, one per polarity: the rows of the positive table that have the same neutral mass, RT and course in
/// the negative one. Files that differ are `error.polpair.files`; `params_json` may be empty.
#[wasm_bindgen]
pub fn cross_polarity(
    read_pos: Function,
    size_pos: f64,
    read_neg: Function,
    size_neg: f64,
    params_json: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_feat::polpair::cross_polarity(
        &mut table_reader(read_pos),
        size_pos as u64,
        &mut table_reader(read_neg),
        size_neg as u64,
        params_json,
    )
    .map_err(js_err)
}

/// The `row/2` of the row with `id`: summaries, identity and one cell per file. An id the table does not have is `error.rowNotFound`. `links` is the
/// `ms2links/1` of `features.ms2_link` (absent: none): `ms2` then lists the links of the row.
#[wasm_bindgen]
pub fn table_row(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
    links: Option<String>,
) -> std::result::Result<String, JsValue> {
    let links = links.as_deref().unwrap_or("");
    core::row_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
        links,
    )
    .map_err(js_err)
}

/// The `row_traces/2` of the row with `id`: XIC of every file, MS1 at the best apex and MS2, read from the `.mzidx` of the series
/// (`index_read(k, offset, length)`, `index_sizes[k]` bytes) within `ppm` of the m/z of the row (positive ppm, negative Da, 0 = the window of the table).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn table_row_traces(
    table_read: Function,
    size: f64,
    samples_json: &str,
    id: u32,
    index_read: Function,
    index_sizes: Vec<f64>,
    ppm: f64,
) -> std::result::Result<String, JsValue> {
    let open = index_opener(&index_read, &index_sizes, "error.badIndex");
    core::row_traces_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        id,
        ppm,
        open,
    )
    .map_err(js_err)
}

/// The `row_traces_set/1` file of the rows `ids` (empty: every row): a header line and one `row_traces/2` per line, the `.mzidx` of every file opened once
/// (`index_read(k, offset, length)`, `index_sizes[k]` bytes). The file a phone reads beside its table.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn table_row_traces_set(
    table_read: Function,
    size: f64,
    samples_json: &str,
    ids: Vec<u32>,
    index_read: Function,
    index_sizes: Vec<f64>,
    ppm: f64,
) -> std::result::Result<String, JsValue> {
    let open = index_opener(&index_read, &index_sizes, "error.badIndex");
    core::row_traces_set_text(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        &ids,
        ppm,
        open,
    )
    .map_err(js_err)
}

/// `samples/1`: `op` is `propose`, `validate`, `per_tp`, `canonical` or `digest` (the ones mzFinder calls); JSON in, JSON out.
#[wasm_bindgen]
pub fn samples(op: &str, input: &str) -> std::result::Result<String, JsValue> {
    core::samples_route(op, input).map_err(js_err)
}

/// `screen.suspects` in the browser: the `screen/1` text `flow run` writes (`mzlab_feat::flow_screen_suspects::screen_text`). `params_json` is the parameters of the step merged with its
/// defaults, `table` the alignment `.mzfeat`, `names_json` the names of the suspect files (a JSON list) and `lists` their bytes joined as `u64 length (little-endian) + bytes` per file,
/// `names_json` may also be `{"suspects":[...],"imported":[...]}`: `lists` then holds the suspect files followed by the imported lists (`.mzsus`), `mgf` the spectra (empty: none) and `formulas` a `formulas/1` text (empty: none).
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_screen_suspects(
    params_json: &str,
    table: &[u8],
    names_json: &str,
    lists: &[u8],
    mgf: &[u8],
    formulas: &[u8],
) -> std::result::Result<String, JsValue> {
    use mzlab_core::json::{self, Value};
    fn opt(b: &[u8]) -> Option<&[u8]> {
        (!b.is_empty()).then_some(b)
    }
    let params = match json::parse(params_json.as_bytes()).map_err(js_err)? {
        Value::Obj(o) => o,
        _ => Vec::new(),
    };
    let (named, imp) =
        mzlab_feat::flow_screen_suspects::unpack_split(names_json, lists).map_err(js_err)?;
    fn view<'a>(v: &'a [(String, &'a [u8])]) -> Vec<(&'a str, &'a [u8])> {
        v.iter().map(|(n, b)| (n.as_str(), *b)).collect()
    }
    let formulas: Vec<&[u8]> = opt(formulas).into_iter().collect();
    mzlab_feat::flow_screen_suspects::screen_text(
        &mzlab_feat::flow_screen_suspects::Params::from_params(&params),
        table,
        (&view(&named), &view(&imp)),
        opt(mgf),
        &formulas,
    )
    .map_err(js_err)
}
