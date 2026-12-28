//! wasm-bindgen bridge of `quant.calibrate@1`, `quant.curve@1` and `quant.kinetics@1`: the texts are `quant::quant_text`, `curve::curve_text` and
//! `kinetics::kinetics_text` of `mzlab_ops::run::table`, the functions `flow run` calls, so the browser and the CLI write the same bytes. A `.wasm` of its own (`flowcal`): the `table` module has no room for them.
//! Errors are JSON `{"error_key","params"}` strings.
#![forbid(unsafe_code)]
use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_ops::run::table::{curve_route, kinetics, quant};
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "flowcal/3";

fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

fn params_of(params_json: &str) -> std::result::Result<Vec<(String, Value)>, JsValue> {
    Ok(
        match mzlab_core::json::parse(params_json.as_bytes()).map_err(js_err)? {
            Value::Obj(o) => o,
            _ => Vec::new(),
        },
    )
}

/// `"warnings":[...]}` closing an answer.
fn warnings_tail(o: &mut Out, warnings: &[String]) {
    o.raw(",\"warnings\":[");
    for (k, w) in warnings.iter().enumerate() {
        if k > 0 {
            o.raw(",");
        }
        o.str(w);
    }
    o.raw("]}");
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// `quant_text` for the browser: `params_json` is the step's parameters merged with its defaults; the answer is the JSON `{"text": <the CSV>, "warnings": [<warn.* keys>]}`.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_quant(
    params_json: &str,
    table: &[u8],
    curves: &[u8],
    samples: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    let (text, warnings) = quant::quant_text(&params, table, curves, samples).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"text\":");
    o.str(&text);
    warnings_tail(&mut o, &warnings);
    Ok(o.0)
}

/// `curve_text` for the browser: the answer is `{"calibration": <calibration/1 text>, "concentrations": <the CSV>, "warnings": [<warn.* keys>]}`.
#[wasm_bindgen]
pub fn flow_curve(
    params_json: &str,
    responses: &[u8],
    standards: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    curve_route::answer(&params, responses, standards).map_err(js_err)
}

/// The Calibration view of the Data tab (`api/curve`): the body of `curve_route::route`, the same answer as `flow_curve`; the app's `lr_curve`.
#[wasm_bindgen]
pub fn quan_curve(body: &str) -> std::result::Result<String, JsValue> {
    curve_route::route(body).map_err(js_err)
}

/// `kinetics_text` for the browser: `uv` is empty when the step has no UV input; the answer is `{"kinetics": <kinetics-series/1 text>, "warnings": [<warn.* keys>]}`. `progress(done, total)` (optional): at most once per 1 % of the ions.
#[wasm_bindgen]
pub fn flow_kinetics(
    params_json: &str,
    areas: &[u8],
    samples: &[u8],
    uv: &[u8],
    progress: Option<js_sys::Function>,
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    let mut tell = |d: usize, t: usize| {
        if let Some(f) = &progress {
            let _ = f.call2(&JsValue::NULL, &(d as f64).into(), &(t as f64).into());
        }
    };
    let (json, warnings) =
        kinetics::kinetics_text_told(&params, areas, samples, uv, &mut tell).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"kinetics\":");
    o.str(&json);
    warnings_tail(&mut o, &warnings);
    Ok(o.0)
}
