//! `table.kinetic_class` in the browser (`.wasm` `flowtab`): the `kinetic-class/1` text of `mzlab_feat::flow_kinetic_class`, the function `flow run` calls.
//! The falls behind the half-lives take nearly all the time: the page asks `flow_kinetic_needed` for their points, several workers fit a share of them
//! with `flow_kinetic_falls`, and the text is written from the joined answers.

use mzlab_core::error::{Error, Result};
use mzlab_core::pace::Pace;
use mzlab_feat::flow_kinetic_class::falls::{fall_of, Fall};
use mzlab_feat::flow_kinetic_class::{falls_needed, kinetic_class_text, kinetic_class_text_from};
use mzlab_feat::flow_ms2::json_params;
use wasm_bindgen::prelude::*;

/// The numbers of `flow_kinetic_falls` as falls, three each.
fn falls_in(numbers: &[f64]) -> Vec<Fall> {
    numbers.as_chunks::<3>().0.to_vec()
}

/// The points of the falls `flow_kinetic_class` needs: before each series the count of its numbers, so the caller can cut the list in shares.
#[wasm_bindgen]
pub fn flow_kinetic_needed(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> std::result::Result<Vec<f64>, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    let points = falls_needed(&params, name, table, samples).map_err(crate::js_err)?;
    let one = |p: &Vec<f64>| std::iter::once(p.len() as f64).chain(p.clone());
    Ok(points.iter().flat_map(one).collect())
}

/// The falls of a share of `flow_kinetic_needed`, three numbers each. `progress(done, total)` (optional): at most once per 1 % of the share.
#[wasm_bindgen]
pub fn flow_kinetic_falls(
    share: &[f64],
    progress: Option<js_sys::Function>,
) -> std::result::Result<Vec<f64>, JsValue> {
    let mut run = || -> Result<Vec<f64>> {
        let mut tell = crate::progress_js::calling(progress.clone());
        let (mut left, mut out, mut pace) = (share, Vec::new(), Pace::new(&mut tell));
        while let Some((n, rest)) = left.split_first() {
            pace.at(share.len() - left.len(), share.len());
            let cut = rest.split_at_checked(*n as usize);
            let (points, after) = cut.ok_or_else(|| Error::new("error.io"))?;
            out.extend(fall_of(points));
            left = after;
        }
        Ok(out)
    };
    run().map_err(crate::js_err)
}

/// The `kinetic-class/1` text of `table.kinetic_class` on `table` (the bytes of a `.mzfeat`, named `name`) with an optional `samples/1` document (empty = none).
/// `falls`: the answers of `flow_kinetic_falls` in the order of the shares; without it they are fitted here. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_kinetic_class(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
    falls: Option<Vec<f64>>,
) -> std::result::Result<String, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    match falls {
        Some(f) => kinetic_class_text_from(&params, name, table, samples, falls_in(&f)),
        None => kinetic_class_text(&params, name, table, samples),
    }
    .map_err(crate::js_err)
}

/// The kinetic block of `table.kinetic_class` (`columns` on) as bytes (`KinBlock::to_bytes`); `flow_table_with_kin` of `flowtab` writes the table from it. Same arguments as `flow_kinetic_class`.
#[wasm_bindgen]
pub fn flow_kinetic_block(
    params_json: &str,
    name: &str,
    table: &[u8],
    samples: &[u8],
    falls: Option<Vec<f64>>,
) -> std::result::Result<Vec<u8>, JsValue> {
    let params = json_params(params_json).map_err(crate::js_err)?;
    let samples = (!samples.is_empty()).then_some(samples);
    let falls = falls.map(|f| falls_in(&f));
    mzlab_feat::flow_kinetic_cols::kinetic_class_block(&params, name, table, samples, falls)
        .map(|k| k.to_bytes())
        .map_err(crate::js_err)
}
