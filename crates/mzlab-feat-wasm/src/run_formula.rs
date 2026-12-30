//! `formula.ms1` in the browser: the rows of the features that read one mzML (`mzlab_feat::flow_formula_ms1::ms1_rows`) and their join into `formulas/1` (`ms1_join`), the
//! functions `flow run` calls. The page calls `flow_ms1_rows` once per file, in the order of the plan, and joins the rows in the order of the table.

use js_sys::Function;
use mzlab_core::json::{write_value, Out, Value};
use mzlab_feat::flow_formula_ms1::classes::classes_texts;
use mzlab_feat::flow_formula_ms1::{ms1_join, ms1_rows_of};
use mzlab_feat::flow_ms2::{json_params, Data};
use wasm_bindgen::prelude::*;

/// The rows of the features whose largest area is in `mzml` (the `index`-th of the `names_json` array of file names), one per line as `position TAB object`. `features` is the CSV of
/// `export.table_csv`; the parameters are the ones of the step as JSON merged with its defaults, without `ion` when the plan does not write it (each file then gives its own).
/// The mzML is `size` bytes read through `read(0, offset, length)`, after its estimate. `budget_mb` is the memory of the engine (0 = the default of the page). Errors are JSON `{"error_key","params"}` texts (`error.memoryBudget`, phase `read`).
#[wasm_bindgen]
pub fn flow_ms1_rows(
    params_json: &str,
    features: &[u8],
    names_json: &str,
    index: usize,
    read: Function,
    size: f64,
    budget_mb: f64,
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let names = json_params(&format!("{{\"n\":{names_json}}}")).map_err(crate::js_err)?;
    let names: Vec<&str> = names
        .first()
        .map(|(_, v)| v.arr())
        .unwrap_or(&[])
        .iter()
        .map(|v| v.str().unwrap_or(""))
        .collect();
    let cap = mzlab_core::budget::MemBudget::from_request(budget_mb).cap();
    let mut src = crate::run_read::blocks(&read, 0, size as u64);
    let mut file = Data::Blocks(&mut *src, size as u64);
    let rows = ms1_rows_of(
        &params,
        features,
        &names,
        (index, &mut file),
        (size as usize, cap),
    )
    .map_err(crate::js_err)?;
    Ok(rows.iter().map(|(n, s)| format!("{n}\t{s}\n")).collect())
}

/// The `formulas/1` text from the objects of the features in the order of the table, one per line.
#[wasm_bindgen]
pub fn flow_ms1_join(rows: &str) -> String {
    let rows: Vec<String> = rows.lines().map(String::from).collect();
    ms1_join(&rows)
}

/// The two CSV tables of `formula.classes` (`mzlab_feat::flow_formula_ms1::classes`) as JSON `{"samples":...,"features":...}`.
#[wasm_bindgen]
pub fn flow_formula_classes(
    params_json: &str,
    table: &[u8],
    formulas: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let texts = classes_texts(&params, table, formulas).map_err(crate::js_err)?;
    let mut out = Out::default();
    let tables = vec![
        ("samples".to_string(), Value::Str(texts.samples)),
        ("features".to_string(), Value::Str(texts.features)),
    ];
    write_value(&mut out, &Value::Obj(tables));
    Ok(out.0)
}

/// The Excel workbook of `formula.classes`, written once to `write(0, bytes)`.
#[wasm_bindgen]
pub fn flow_formula_classes_xlsx(
    params_json: &str,
    table: &[u8],
    formulas: &[u8],
    write: Function,
) -> std::result::Result<(), JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let texts = classes_texts(&params, table, formulas).map_err(crate::js_err)?;
    let bytes = js_sys::Uint8Array::from(texts.workbook.as_slice());
    write.call2(&JsValue::NULL, &0.0.into(), &bytes)?;
    Ok(())
}

/// The objects of the features for the PFAS evidence (`pfas_features`: formula, MD/C, m/C), one per line. `table` is the CSV of `export.table_csv`.
#[wasm_bindgen]
pub fn flow_pfas_features(params_json: &str, table: &[u8]) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let rows = mzlab_feat::flow_pfas::pfas_features(&params, table).map_err(crate::js_err)?;
    Ok(rows.join("\n"))
}

/// The best MS2 scan per feature in one file (`name`, an mzML or a `.mzidx` of `size` bytes read through `read(0, offset, length)`), as `position TAB evidence TAB object` lines.
#[wasm_bindgen]
pub fn flow_pfas_ms2(
    params_json: &str,
    table: &[u8],
    name: &str,
    read: Function,
    size: f64,
    budget_mb: f64,
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let cap = mzlab_core::budget::MemBudget::from_request(budget_mb).cap();
    let mut src = crate::run_read::blocks(&read, 0, size as u64);
    let mut file = Data::Blocks(&mut *src, size as u64);
    let rows =
        mzlab_feat::flow_pfas::pfas_ms2_rows(&params, table, name, &mut file, (size as usize, cap))
            .map_err(crate::js_err)?;
    Ok(rows.join("\n"))
}

/// The `pfas/1` text from the lines of `flow_pfas_features` and of every `flow_pfas_ms2` (files in order), `n_files` being the number of files searched.
#[wasm_bindgen]
pub fn flow_pfas_join(
    params_json: &str,
    table: &[u8],
    features: &str,
    ms2: &str,
    n_files: u32,
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let (f, m): (Vec<String>, Vec<String>) = (
        features.lines().map(String::from).collect(),
        ms2.lines().map(String::from).collect(),
    );
    mzlab_feat::flow_pfas::pfas_join(&params, table, &f, &m, n_files as usize)
        .map_err(crate::js_err)
}
