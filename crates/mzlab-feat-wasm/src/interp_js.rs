//! JS exports of `interp`; the plain functions are `mzlab_ops::run::feat::interp`.

use crate::interp::{link_params, position_text, refilter_text, review_text};
use crate::{js_err, to_sink, JsReader};
use js_sys::Function;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_feat::interp::run::{run_observed, run_to};
use mzlab_feat::interp::Apart;
use wasm_bindgen::prelude::*;

/// The `.mzfeat` of `table_read` (`size` bytes) with the block `interp`, written to `write(offset, bytes)`: `{"bytes", "sha256"}`. The `.mzidx` of the
/// series come as `index_read(k, offset, length)` with `index_sizes[k]` bytes; `infusion` are the positions of the infusion files in the series (none when there
/// is none). `parent_json` is the parent of the series and `registry` the `hypotheses/3` JSON (may be empty).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn interp_build(
    table_read: Function,
    size: f64,
    parent_json: &str,
    registry: &str,
    polarity: i32,
    index_read: Function,
    index_sizes: Vec<f64>,
    infusion: Vec<i32>,
    qc: Vec<i32>,
    write: Function,
) -> std::result::Result<String, JsValue> {
    let open = |k: usize| -> Result<Index<JsReader>> {
        let size = *index_sizes
            .get(k)
            .ok_or_else(|| Error::new("error.badIndex"))?;
        Index::open(
            JsReader {
                read: index_read.clone(),
                k: k as u32,
            },
            size as u64,
        )
    };
    let mut table = JsReader {
        read: table_read,
        k: 0,
    };
    let mut inf = infusion
        .iter()
        .filter(|&&k| k >= 0)
        .map(|&k| open(k as usize))
        .collect::<Result<Vec<_>>>()
        .map_err(js_err)?;
    let (inf_at, qc_at) = (positions(&infusion), positions(&qc));
    to_sink(write, |sink| {
        run_to(
            &mut table,
            size as u64,
            parent_json,
            registry,
            polarity.signum() as i8,
            &mut |k| open(k),
            &mut inf,
            Apart {
                infusion: &inf_at,
                qc: &qc_at,
            },
            sink,
        )
    })
}

/// The positions of a list of file numbers; a negative one is none.
fn positions(list: &[i32]) -> Vec<usize> {
    list.iter()
        .filter(|&&k| k >= 0)
        .map(|&k| k as usize)
        .collect()
}

/// The `interp/1` of the row with `id` of the `.mzfeat` (`size` bytes); `null` when the row was not interpreted or the file has no block.
#[wasm_bindgen]
pub fn table_interp(
    table_read: Function,
    size: f64,
    id: u32,
) -> std::result::Result<String, JsValue> {
    let mut table = JsReader {
        read: table_read,
        k: 0,
    };
    let row = mzlab_feat::interp::store::read_row(&mut table, size as u64, id).map_err(js_err)?;
    Ok(row.unwrap_or_else(|| "null".into()))
}

/// `tp.link@2` after the proofs, in the browser: `interp_build` over the table `table` that `tp_link_evidence` made, with the thresholds of the step
/// (`params`, a JSON object; a missing name keeps the default). `parent`, `registry`, `polarity` and `infusion` are what `tp_link_evidence` gave. Returns the
/// `tp-hypotheses-input/1` of the products, empty when the parent has no structure.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn tp_link_interp(
    table: &[u8],
    parent: &str,
    registry: &str,
    polarity: i32,
    params: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
    infusion: Vec<i32>,
    qc: Vec<i32>,
    write: Function,
) -> std::result::Result<String, JsValue> {
    let set = mzlab_core::json::parse(params.as_bytes()).map_err(js_err)?;
    let link = link_params(&|n| set.get(n).and_then(Value::f64));
    let open = |k: usize| -> Result<Index<JsReader>> {
        let size = *index_sizes
            .get(k)
            .ok_or_else(|| Error::new("error.badIndex"))?;
        Index::open(
            JsReader {
                read: index_read.clone(),
                k: k as u32,
            },
            size as u64,
        )
    };
    let mut inf = infusion
        .iter()
        .filter(|&&k| k >= 0)
        .map(|&k| open(k as usize))
        .collect::<Result<Vec<_>>>()
        .map_err(js_err)?;
    // what the hypothesis sidecar is made from, told to the caller: the structures are in another .wasm (`molkit` `tp_hypotheses`)
    let mut sidecar = String::new();
    let mut names = Vec::new();
    for k in 0..index_sizes.len() {
        names.push(open(k).map_err(js_err)?);
    }
    let (inf_at, qc_at) = (positions(&infusion), positions(&qc));
    to_sink(write, |sink| {
        run_observed(
            &mut mzlab_feat::store::Slice(table),
            table.len() as u64,
            (parent, registry, polarity.signum() as i8),
            &link,
            &mut |k| open(k),
            &mut inf,
            Apart {
                infusion: &inf_at,
                qc: &qc_at,
            },
            sink,
            |input, output| {
                sidecar = mzlab_feat::row::hypotheses::request(input, output, &mut names)?
                    .unwrap_or_default();
                Ok(())
            },
        )
    })?;
    Ok(sidecar)
}

fn getter(params: &str) -> std::result::Result<Value, JsValue> {
    mzlab_core::json::parse(params.as_bytes()).map_err(js_err)
}

/// `tp.filter@2` in the browser: the `filtri/1` of the table `tp` under the thresholds in `params` (a JSON object) and the hypotheses of the parent.
#[wasm_bindgen]
pub fn tp_refilter(
    tp: &[u8],
    hypotheses: &str,
    params: &str,
) -> std::result::Result<String, JsValue> {
    let set = getter(params)?;
    refilter_text(&|n| set.get(n).and_then(Value::f64), tp, hypotheses).map_err(js_err)
}

#[wasm_bindgen]
pub fn tp_review(tp: &[u8], decisions: &str) -> std::result::Result<String, JsValue> {
    review_text(tp, decisions).map_err(js_err)
}

/// `tp.position` in the browser: the `sites/1` of the table `tp` for the parent `smiles` / `formula` (neutral) under the thresholds in `params`.
#[wasm_bindgen]
pub fn tp_position(
    tp: &[u8],
    smiles: &str,
    formula: &str,
    params: &str,
) -> std::result::Result<String, JsValue> {
    let set = getter(params)?;
    position_text(&|n| set.get(n).and_then(Value::f64), tp, smiles, formula).map_err(js_err)
}

/// `export.inclusion` in the browser: the inclusion list of `products` (a JSON list, or the bytes of the `.mzfeat` of `tp.link`) under the step's parameters merged with its defaults;
/// an empty `adducts` takes the default of the polarity of the products (`mzlab_feat::export_inclusion_tp`, the function `flow run` calls); a `table` and its
/// `samples` (both empty = none) add the contaminant columns.
#[wasm_bindgen]
pub fn flow_inclusion(
    params: &str,
    products: &[u8],
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    use mzlab_feat::export_inclusion_tp::BlankArgs;
    let set = getter(params)?;
    let adducts = set.get("adducts").and_then(Value::str);
    let half = set.get("rt_window").and_then(Value::f64).unwrap_or(0.5);
    // An empty table = no blank check (the plain list), the same rule as the optional ports of the step.
    let blank = (!table.is_empty() || !samples.is_empty()).then(|| BlankArgs {
        table,
        samples,
        fold: set
            .get("blank_fold")
            .and_then(Value::f64)
            .unwrap_or(mzlab_feat::contaminant::DEFAULT_FOLD),
        tol: set.get("blank_tol").and_then(Value::f64).unwrap_or(0.0),
    });
    mzlab_feat::export_inclusion_tp::inclusion_csv_of(products, adducts, half, blank)
        .map_err(js_err)
}

/// The contaminant columns of the target list of `features.union` in the browser: the `csv` of the join (`union_tables` of the `rotte` `.wasm`) flagged
/// against the blank `table` and its `samples` under `blank_fold` / `blank_tol` of `params` (`mzlab_feat::contaminant::flag_list`, the function `flow run` calls).
#[wasm_bindgen]
pub fn flow_union_flag(
    params: &str,
    csv: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let set = getter(params)?;
    let num = |k: &str, d: f64| set.get(k).and_then(Value::f64).unwrap_or(d);
    let fold = num("blank_fold", mzlab_feat::contaminant::DEFAULT_FOLD);
    mzlab_feat::contaminant::flag_list(csv, table, samples, fold, num("blank_tol", 0.0))
        .map_err(js_err)
}

/// The changed sites against the reactivity of the parent in the browser: `fukui-sites/1` of a `sites/1` (`tp.position`) and the `reatt/1` of the same
/// parent (`structure.reactivity`); `csv` gives the table form instead (`mzlab_feat::interp::fukui_sites`).
#[wasm_bindgen]
pub fn fukui_sites(sites: &str, reatt: &str, csv: bool) -> std::result::Result<String, JsValue> {
    use mzlab_feat::interp::fukui_sites::{fukui_sites_csv, fukui_sites_json};
    if csv {
        fukui_sites_csv(sites, reatt).map_err(js_err)
    } else {
        fukui_sites_json(sites, reatt).map_err(js_err)
    }
}

/// `structure.render` in the browser: `drawings/1` of the `sites/1` file over the parent file (`mzlab_feat::interp::redraw::render_text`, the function
/// `flow run` calls).
#[wasm_bindgen]
pub fn flow_render(sites: &[u8], parent: &[u8]) -> std::result::Result<String, JsValue> {
    mzlab_feat::interp::redraw::render_text(sites, parent).map_err(js_err)
}

/// `tp.suspects` in the browser: the `.mzfeat` of the registry `hypotheses` under the parameters in `params` (`mzlab_feat::flow_suspects::suspects_table`, the function `flow run` calls).
#[wasm_bindgen]
pub fn flow_suspects(params: &str, hypotheses: &[u8]) -> std::result::Result<Vec<u8>, JsValue> {
    let params = mzlab_feat::flow_ms2::json_params(params).map_err(js_err)?;
    mzlab_feat::flow_suspects::suspects_table(&params, hypotheses).map_err(js_err)
}
