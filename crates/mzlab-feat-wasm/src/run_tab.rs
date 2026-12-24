//! The Flow table steps that do not fit the `table` module, in the browser (`.wasm` `flowtab`): `table.drift` (`mzlab_feat::flow_drift::drift_text`), `qc.run_order` (`mzlab_feat::runorder::runorder_text`),
//! `report.methods` (`mzlab_feat::methods::methods_text`), `report.methods_sheet` (`mzlab_feat::methods::sheets`), `export.annotations` (`mzlab_feat::flow_export_annot`), `export.fbmn_bundle` (`mzlab_feat::flow_fbmn`), `quant.semi_estimate` (`mzlab_feat::flow_semi`), `chrom.transitions` (`mzlab_feat::transitions`), `features.group` (`mzlab_feat::ionnet`), `features.companions` (`mzlab_feat::companions`), `features.union` (`mzlab_feat::union::series_csv`, the join is in `rotte`) and `table.plausible` (`mzlab_feat::plausible::plausible_text`), the functions `flow run` calls.
//! Loaded by the page only when one of these steps runs.

use mzlab_feat::flow_ms2::{json_params, manifest_of, Data, Source};
use wasm_bindgen::prelude::*;

/// The `deriva/1` text of `table` (the bytes of a `.mzfeat`) under the QC files of `samples` and the batches of `design`; `params_json` is the step's parameters merged with its defaults.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_drift(
    params_json: &str,
    table: &[u8],
    samples: &[u8],
    design: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::flow_drift::drift_text(&params, table, samples, design).map_err(crate::js_err)
}

/// The `ionnet/1` text of `table` (the bytes of a per-ion `.mzfeat`) and its warnings; `params_json` is the step's parameters merged with its defaults,
/// `budget_mb` the memory of the engine (0 = the default of the page). Errors are JSON `{"error_key","params"}` texts (`error.memoryBudget`, phase `group`).
#[wasm_bindgen]
pub fn flow_group(
    params_json: &str,
    table: &[u8],
    budget_mb: f64,
) -> std::result::Result<Grouped, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let budget = mzlab_core::budget::MemBudget::from_request(budget_mb);
    let g = mzlab_feat::ionnet::group_text(&params, table, &budget).map_err(crate::js_err)?;
    Ok(Grouped(g))
}

/// What `flow_group` made: the text (taken once, not copied) and the `warn.*` keys of the record as a JSON array.
#[wasm_bindgen]
pub struct Grouped(mzlab_feat::ionnet::Grouped);

#[wasm_bindgen]
impl Grouped {
    pub fn take_text(&mut self) -> String {
        std::mem::take(&mut self.0.text)
    }
    pub fn warnings(&self) -> String {
        let mut o = mzlab_core::json::Out::default();
        o.raw("[");
        for (k, w) in self.0.warnings.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
        o.0
    }
}

/// The `runorder/1` text of the sample table `samples`; `design` holds the batches (`design/1`), empty for none (the batch of the sample table). `params_json` is the step's parameters merged with its defaults.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_runorder(
    params_json: &str,
    samples: &[u8],
    design: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let design = (!design.is_empty()).then_some(design);
    mzlab_feat::runorder::runorder_text(&params, samples, design).map_err(crate::js_err)
}

/// The Markdown methods text of `run`, a `run-report/2` text.
#[wasm_bindgen]
pub fn flow_methods(params_json: &str, run: &[u8]) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::methods::methods_text(&params, run).map_err(crate::js_err)
}

/// The `.xlsx` workbook of `report.methods_sheet` for `run`, a `run-report/2` text: `samples` is the `samples/1` of its files (empty when the plan
/// has none) and `registry` the `step/1` descriptors of the steps the run used, which give every parameter its default and its unit.
#[wasm_bindgen]
pub fn flow_methods_sheet(
    run: &[u8],
    samples: &[u8],
    registry: &[u8],
) -> std::result::Result<Vec<u8>, JsValue> {
    let samples = (!samples.is_empty()).then_some(samples);
    let registry = (!registry.is_empty()).then_some(registry);
    mzlab_feat::methods::sheets::methods_workbook(run, samples, registry).map_err(crate::js_err)
}

/// The CSV of `export.annotations` for `table` (the bytes of a `.mzfeat`); the upstream files are packed as `manifest` (JSON `[{"port","name","len"}]`) over the concatenated bytes `blob`.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_export_annot(
    params_json: &str,
    table: &[u8],
    manifest: &str,
    blob: &[u8],
) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_export_annot::export_text_packed(params_json, table, manifest, blob)
        .map_err(crate::js_err)
}

/// The files of `export.fbmn_bundle` as JSON `{"quant","mgf","pairs","warnings"}` for `table` (the bytes of a `.mzfeat`), the MGF of `spectra.ms2` and the `ionnet/1` text of `features.group` (empty when the plan has none).
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_fbmn(table: &[u8], mgf: &[u8], groups: &[u8]) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_fbmn::bundle_json(table, mgf, groups).map_err(crate::js_err)
}

/// The result of `quant.semi_estimate` as JSON `{"csv","model","warnings"}` for `table` (the bytes of a `.mzfeat`), the standards CSV and the parameters `{"unit"}` (empty = defaults).
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_semi(
    table: &[u8],
    standards: &[u8],
    params: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_semi::estimate_json(table, standards, params).map_err(crate::js_err)
}

/// The CSV of `chrom.transitions` for the transition table `table` (a CSV) over the mzML files of `manifest` (JSON `[{"name","len"}]`, in the order of the plan)
/// that `read(k, offset, length)` gives, each read in blocks after its estimate, within `budget_mb` (0 = the default of the page). Errors are JSON `{"error_key","params"}` texts (`error.memoryBudget`, phase `read`).
#[wasm_bindgen]
pub fn flow_transitions(
    params_json: &str,
    table: &str,
    manifest: &str,
    read: js_sys::Function,
    budget_mb: f64,
) -> std::result::Result<String, JsValue> {
    let cap = mzlab_core::budget::MemBudget::from_request(budget_mb).cap();
    let params = json_params(params_json).map_err(crate::js_err)?;
    let list = manifest_of(manifest, "err.transitions.manifest").map_err(crate::js_err)?;
    let mut srcs: Vec<_> = (0..list.len())
        .map(|k| crate::run_read::blocks(&read, k as u32, list[k].1))
        .collect();
    let mut files: Vec<Source> = list
        .iter()
        .zip(&mut srcs)
        .map(|(f, r)| (f.0.as_str(), Data::Blocks(&mut **r, f.1)))
        .collect();
    mzlab_feat::transitions::transitions_text_of(&params, table, &mut files, cap)
        .map_err(crate::js_err)
}

/// The CSV of `chrom.uv_peaks` over the mzML files of `manifest` (JSON `[{"name","len"}]`) that `read(k, offset, length)` gives, each read in blocks after its estimate, within `budget_mb`
/// (0 = the default of the page). Errors are JSON `{"error_key","params"}` texts (`error.memoryBudget`, phase `read`; `err.pda.none`).
#[wasm_bindgen]
pub fn flow_uv_peaks(
    params_json: &str,
    manifest: &str,
    read: js_sys::Function,
    budget_mb: f64,
) -> std::result::Result<String, JsValue> {
    let cap = mzlab_core::budget::MemBudget::from_request(budget_mb).cap();
    let params = json_params(params_json).map_err(crate::js_err)?;
    let list = manifest_of(manifest, "err.uv.manifest").map_err(crate::js_err)?;
    let mut srcs: Vec<_> = (0..list.len())
        .map(|k| crate::run_read::blocks(&read, k as u32, list[k].1))
        .collect();
    let mut files: Vec<Source> = list
        .iter()
        .zip(&mut srcs)
        .map(|(f, r)| (f.0.as_str(), Data::Blocks(&mut **r, f.1)))
        .collect();
    mzlab_feat::uv_text::uv_text_of(&params, &mut files, cap).map_err(crate::js_err)
}

/// The `plausible/1` text of `table` (the bytes of a `.mzfeat`); `params_json` is the step's parameters merged with its defaults (the limits of `plausible::Limits`).
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_plausible(params_json: &str, table: &[u8]) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    mzlab_feat::plausible::plausible_text(&params, table).map_err(crate::js_err)
}

/// The `companions/1` text of `table` (the bytes of a unit-mass `.mzfeat`) and its warnings; `params_json` is the step's parameters merged with its defaults.
/// Errors are JSON `{"error_key","params"}` texts (`err.flow.companions.list`).
#[wasm_bindgen]
pub fn flow_companions(
    params_json: &str,
    table: &[u8],
) -> std::result::Result<Companioned, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let m = mzlab_feat::companions::companions_text(&params, table).map_err(crate::js_err)?;
    Ok(Companioned(m))
}

/// What `flow_companions` made: the text (taken once, not copied) and the `warn.*` keys of the record as a JSON array.
#[wasm_bindgen]
pub struct Companioned(mzlab_feat::companions::Made);

#[wasm_bindgen]
impl Companioned {
    pub fn take_text(&mut self) -> String {
        std::mem::take(&mut self.0.text)
    }
    pub fn warnings(&self) -> String {
        let mut o = mzlab_core::json::Out::default();
        o.raw("[");
        for (k, w) in self.0.warnings.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
        o.0
    }
}

/// The CSV of one series table (`mzlab_feat::union::series_csv`): the page sends the CSVs of all the series to the `rotte` module (`union_tables`, the same
/// `series_union::run` that `flow run` calls), so the join itself is not linked here. `pols` (`flow_table_polarity` of each table joined by commas, or
/// empty) and `k`, this table's place, give its `polarity` column (`union::series_signs`). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_series_csv(
    table: &[u8],
    aligned: bool,
    pols: &str,
    k: usize,
) -> std::result::Result<String, JsValue> {
    use mzlab_feat::union as u;
    // `aligned` (the step parameter `states` is set): one state column per file, `mzlab_feat::union::aligned_csv`
    let csv = if aligned {
        u::aligned_csv(table)
    } else {
        u::series_csv(table)
    };
    let sign = u::series_signs(&ints(pols)).get(k).copied().unwrap_or("");
    csv.map(|c| u::signed_csv(c, sign)).map_err(crate::js_err)
}

/// The polarity a series table was made in (`mzlab_feat::union::table_polarity`): 1, -1, 0 when unknown or 2 for a CSV carrying row signs.
#[wasm_bindgen]
pub fn flow_table_polarity(table: &[u8]) -> std::result::Result<i32, JsValue> {
    mzlab_feat::union::table_polarity(table).map_err(crate::js_err)
}

/// The `union/1` text of `union_tables` with the polarity choice of each table (`union::signs_logged`; `names` one per line, `pols` as for
/// `flow_series_csv`, both in the plan order).
#[wasm_bindgen]
pub fn flow_union_log(
    doc: String,
    names: &str,
    pols: &str,
) -> std::result::Result<String, JsValue> {
    let names: Vec<String> = names.split('\n').map(String::from).collect();
    mzlab_feat::union::signs_logged(doc, &names, &ints(pols)).map_err(crate::js_err)
}

/// The signs joined by commas (`1,-1,0`): `-` makes a word negative, any digit other than 0 positive, anything else 0 (by bytes: `str::parse` costs size).
fn ints(text: &str) -> Vec<i32> {
    text.split(',')
        .map(|w| {
            if w == "2" {
                return 2;
            }
            let b = w.as_bytes();
            let n = i32::from(b.iter().any(|c| (b'1'..=b'9').contains(c)));
            if b.first() == Some(&b'-') {
                -n
            } else {
                n
            }
        })
        .collect()
}

/// The `pair/1` text of a positive and a negative table (the bytes of two `.mzfeat`, named as the page names them): the pairs by neutral mass and RT
/// (`mzlab_feat::pair::pair_text`, the function `flow run` calls); the CSV of the pairs is in its `csv` member. `params_json` is the step's parameters
/// merged with its defaults. Errors are JSON `{"error_key","params"}` texts (`err.pair.param`, `err.pair.table`, `err.pair.empty`).
#[wasm_bindgen]
pub fn flow_pair(
    params_json: &str,
    pos_name: &str,
    pos: &[u8],
    neg_name: &str,
    neg: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let m = mzlab_feat::pair::pair_text(&params, (pos_name, pos), (neg_name, neg))
        .map_err(crate::js_err)?;
    Ok(m.doc)
}

/// `table` (a `.mzfeat`) with the class columns of `table.kinetic_class` (`kin`: the bytes of `flow_kinetic_block`): the bytes `flow run` writes for the port `features`.
#[wasm_bindgen]
pub fn flow_table_with_kin(table: &[u8], kin: &[u8]) -> std::result::Result<Vec<u8>, JsValue> {
    let k = mzlab_feat::kin_block::KinBlock::from_bytes(kin).ok_or_else(|| {
        crate::js_err(
            mzlab_core::error::Error::new("err.compare.input")
                .with("detail", "the class block is cut short"),
        )
    })?;
    mzlab_feat::flow_kinetic_cols::table_with_kin(table, &k).map_err(crate::js_err)
}

/// Optional reports of an attribution table. Retain the session across edits.
#[wasm_bindgen]
#[derive(Default)]
pub struct ReportSession(mzlab_feat::flow_reports::Cache);

#[wasm_bindgen]
impl ReportSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn run(&mut self, request: &[u8]) -> std::result::Result<String, JsValue> {
        self.0.run(request).map_err(crate::js_err)
    }
}
