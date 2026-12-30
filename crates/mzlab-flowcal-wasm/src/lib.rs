//! wasm-bindgen bridge of `quant.calibrate@1`, `quant.curve@1` and `quant.kinetics@1`: the texts are `quant::quant_text`, `curve::curve_text` and
//! `kinetics::kinetics_text` of `mzlab_ops::run::table`, the functions `flow run` calls, so the browser and the CLI write the same bytes. A `.wasm` of its own (`flowcal`): the `table` module has no room for them.
//! Errors are JSON `{"error_key","params"}` strings.
#![forbid(unsafe_code)]
use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_ops::run::table::{competition, curve_route, kinetics, kinetics_fits, quant};
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "flowcal/5";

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

/// The points `quant.kinetics` fits, for `flow_kinetics_fit`: before each series the count of its numbers, so the caller can cut the list in shares.
/// `uv` is empty when the step has no UV input.
#[wasm_bindgen]
pub fn flow_kinetics_needed(
    params_json: &str,
    areas: &[u8],
    samples: &[u8],
    uv: &[u8],
) -> std::result::Result<Vec<f64>, JsValue> {
    let params = params_of(params_json)?;
    let job = kinetics::prepare(&params, areas, samples, uv).map_err(js_err)?;
    Ok(kinetics_fits::pack(&job.needed()))
}

/// The fits of a share of `flow_kinetics_needed`, for `flow_kinetics`. `progress(done, total)` (optional): at most once per 1 % of the share.
#[wasm_bindgen]
pub fn flow_kinetics_fit(
    params_json: &str,
    share: &[f64],
    progress: Option<js_sys::Function>,
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    let mut tell = |d: usize, t: usize| {
        if let Some(f) = &progress {
            let _ = f.call2(&JsValue::NULL, &(d as f64).into(), &(t as f64).into());
        }
    };
    kinetics_fits::fit_packed(&params, share, &mut tell).map_err(js_err)
}

/// `kinetics_text` for the browser from the shares of `flow_kinetics_fit`, in order; the answer is `{"kinetics": <kinetics-series/1 text>, "warnings": [<warn.* keys>]}`.
#[wasm_bindgen]
pub fn flow_kinetics(
    params_json: &str,
    areas: &[u8],
    samples: &[u8],
    uv: &[u8],
    shares: Vec<String>,
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    let job = kinetics::prepare(&params, areas, samples, uv).map_err(js_err)?;
    let fits = kinetics_fits::joined(&shares).map_err(js_err)?;
    let (json, warnings) = job.finish(fits).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"kinetics\":");
    o.str(&json);
    warnings_tail(&mut o, &warnings);
    Ok(o.0)
}

/// `competition_text` for the browser: the answer is `{"competition": <competition/1 text>, "warnings": [<warn.* keys>]}`; `areas` is empty when not wired.
#[wasm_bindgen]
pub fn flow_competition(
    params_json: &str,
    runs: &[u8],
    areas: &[u8],
) -> std::result::Result<String, JsValue> {
    let params = params_of(params_json)?;
    let (json, warnings) = competition::competition_text(&params, runs, areas).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"competition\":");
    o.str(&json);
    warnings_tail(&mut o, &warnings);
    Ok(o.0)
}

/// `api/manauto`: every peak of every channel of every sample, found by the engine and grouped by time (`manint::auto_text`): `{"windows","log","groups",
/// "unmatched"}`; `params` is `{}` or the engine's numbers; "E" + JSON = the user's error. In `flowcal`, not in the engine: only the
/// integrations table asks it, so it loads at that first request (#9767).
#[wasm_bindgen]
pub fn manual_auto(files: &str, params: &str) -> String {
    match mzlab_core::manint::auto_text(files, params) {
        Ok(json) => json,
        Err(e) => format!("E{}", e.to_json()),
    }
}
