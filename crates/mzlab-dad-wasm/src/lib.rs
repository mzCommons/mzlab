//! wasm-bindgen bridge of the DAD analysis: `/api/uvpurity`, `/api/pdasub` and the UV-Vis slot of a feature (`feature-uv/1`). A `.wasm` of its own, loaded by the worker on the
//! first UV analysis; the engine keeps the views of the optical matrix and hands over the matrix as bytes (`item_pda_matrix`, `transport::encode_dad`), so the answers are
//! those of the app and the CLI, which run the same functions. Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use mzlab_bridge::error_json;
use mzlab_core::transport::decode_dad;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("dad/1");

/// `/api/uvpurity` (`dad-purity/1`): the purity of `rt0`..`rt1` over `nm0`..`nm1` (whole range when not finite) in the matrix `dad`, the `--set` parameters as JSON `set`.
#[wasm_bindgen]
pub fn dad_purity(
    dad: &[u8],
    rt0: f64,
    rt1: f64,
    nm0: f64,
    nm1: f64,
    set: &str,
) -> Result<String, JsValue> {
    let d = decode_dad(dad).map_err(|e| error_json(&e))?;
    let ask = mzlab_core::wiff::dad_purity::Ask {
        rt0,
        rt1,
        nm0,
        nm1,
        set: set.to_string(),
    };
    mzlab_core::wiff::dad_purity::purity_json(&d, &ask).map_err(|e| error_json(&e))
}

/// `/api/pdasub`: the matrix `a` minus the matrix `b`, `view` and `scale` as the route takes them (`itemroutes::pda_sub_args`).
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn dad_subtract(
    a: &[u8],
    b: &[u8],
    view: &str,
    v0: f64,
    v1: f64,
    scale: &str,
    shift: f64,
    auto: bool,
) -> Result<String, JsValue> {
    let (o, v) = mzlab_core::itemroutes::pda_sub_args(view, v0, v1, scale, shift, auto)
        .map_err(|e| error_json(&e))?;
    let (da, db) = (
        decode_dad(a).map_err(|e| error_json(&e))?,
        decode_dad(b).map_err(|e| error_json(&e))?,
    );
    mzlab_core::itemroutes::pda_subtract_data(&da, &db, &o, v).map_err(|e| error_json(&e))
}

/// The UV-Vis slot of a feature (`feature-uv/1`) for the matrix `a`, against `blank` (empty: none); `query` is the table's answer, `delay` in minutes (`user`) or, when
/// it is not finite, the estimate in `delay_answer` (the `/api/delay` answer of the file: `auto`, or `none` when no UV peak matches the TIC).
#[wasm_bindgen]
pub fn dad_uv(
    a: &[u8],
    blank: &[u8],
    query: &str,
    delay: f64,
    delay_answer: &str,
) -> Result<String, JsValue> {
    let da = decode_dad(a).map_err(|e| error_json(&e))?;
    let db = if blank.is_empty() {
        None
    } else {
        Some(decode_dad(blank).map_err(|e| error_json(&e))?)
    };
    let (delay, source) = if delay.is_finite() {
        (delay, "user")
    } else {
        let (d, src, _, _) = mzlab_core::uvfeat::delay_from_answer(delay_answer);
        (d, src)
    };
    mzlab_core::uvfeat::uv_feature_json(&da, db.as_ref(), query, delay, source)
        .map_err(|e| error_json(&e))
}
