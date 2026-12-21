//! `rpc` op `peaks`: the peak measures of `qualita.js` (`window.QUALITA`) in the app, which carries no engine `.wasm` (APP-ENGINE-WASM-GAP). The page
//! sends the name of the `.wasm` export `peaks-worker.js` would call and its arguments in order (`peaks-kernel.js`); this calls the same body in
//! `mzlab_core::peakq::page_kernels` / `page_kernels_text`. A number that JSON cannot hold travels as text ("NaN", "Infinity", "-Infinity", "-0"), so every
//! argument arrives with its bits. Answer: the text of a text kernel, else little-endian `f64`: the return value, then the `out` buffer.

use mzlab_core::error::{Error, Result};
use mzlab_core::peakq::page_kernels as k;
use mzlab_core::peakq::page_kernels_text as t;
use serde_json::Value;

use crate::rpc::{text, Answer};

/// One argument as a number: a JSON number, or the text of one JSON cannot hold; anything else is NaN, as `Number(undefined)` is in the page.
fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s == "-0" => -0.0,
        Value::String(s) => s.parse().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
}

/// One argument as an array of numbers (a `Float64Array` of the page).
fn arr(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().map(num).collect())
        .unwrap_or_default()
}

/// A count or index argument, as wasm-bindgen turns a JS number into `u32` (truncated, wrapped; NaN = 0).
fn u(v: &Value) -> u32 {
    let x = num(v);
    if x.is_finite() {
        (x.trunc() as i64) as u32
    } else {
        0
    }
}

/// The answer of a kernel that fills `out`: its return value, then `out`.
fn bytes(ret: f64, out: &[f64]) -> Result<Answer> {
    Ok(Answer::Bytes(
        std::iter::once(ret)
            .chain(out.iter().copied())
            .flat_map(f64::to_le_bytes)
            .collect(),
    ))
}

/// `p` = `{fn, a: [arguments], out: length of the out buffer}`.
pub(crate) fn run(p: &Value) -> Result<Answer> {
    let a = |i: usize| &p["a"][i];
    let (f, n) = (|i| arr(a(i)), |i| num(a(i)));
    let b = |i: usize| a(i).as_bool().unwrap_or(false);
    let mut out = vec![0.0; p["out"].as_u64().unwrap_or(0).min(1 << 26) as usize];
    let r = match p["fn"].as_str().unwrap_or("") {
        "detect_peaks" => k::detect_peaks(&f(0), &f(1), u(a(2)) as u8, &mut out),
        "auto_integrate" => {
            k::auto_integrate(&f(0), &f(1), n(2), n(3), u(a(4)), n(5), n(6), &mut out)
        }
        "lr_edges" => k::lr_edges(&f(0), &f(1), n(2), b(3), &f(4), &mut out),
        "peak_quality" => k::peak_quality(&f(0), &f(1), u(a(2)), u(a(3)), &mut out),
        "label_peaks" => k::label_peaks(&f(0), &f(1), u(a(2)), n(3), n(4), b(5), &mut out),
        "main_peak" => k::main_peak(&f(0), &f(1), b(2), &mut out),
        "flat_window" => k::flat_window(&f(0), n(1), u(a(2)), &mut out),
        "trace_fondo" => k::trace_fondo(&f(0), &f(1), &f(2), &mut out),
        "fondo_front" => return bytes(k::fondo_front(&f(0), &f(1)), &[]),
        "peak_area" => return text(t::peak_area(&f(0), &f(1), n(2), n(3), u(a(4)), &f(5))),
        "blank_ratio" => {
            return text(t::blank_ratio(
                &f(0),
                &f(1),
                &f(2),
                &f(3),
                &f(4),
                &f(5),
                a(6).as_str().unwrap_or(""),
            ))
        }
        "window_end" => {
            return text(t::window_end(
                &f(0),
                n(1),
                n(2),
                n(3),
                u(a(4)) as i32,
                n(5),
                n(6),
            ))
        }
        "lr_auto_integrate" => return text(t::lr_auto_integrate(&f(0), &f(1), n(2), n(3), &f(4))),
        "noise_floor" => return text(t::noise_floor(&f(0), &f(1), &f(2), &f(3))),
        "trace_candidates" => return text(t::trace_candidates(&f(0), &f(1), &f(2))),
        "lr_click" => return text(t::lr_click(&f(0), &f(1), n(2), b(3), &f(4), &f(5))),
        "hr_click" => return text(t::hr_click(&f(0), &f(1), n(2), n(3), &f(4), &f(5))),
        other => return Err(Error::new("rpc.unknown").with("op", other)),
    };
    bytes(f64::from(r), &out)
}

/// `rpc` op `msncomplete`: the view of a saved fragmentation graph that has none (the window that opens a graph file), the body of the `complete` export
/// of the `msngrafo` `.wasm`, which the app does not carry. `p` = `{json}`; a refusal is the same `{error_key, params}` the export throws.
pub(crate) fn msn_complete(p: &Value) -> Result<Answer> {
    text(mzlab_core::msngraph::completa(
        p["json"].as_str().unwrap_or(""),
    )?)
}

/// `rpc` op `fragatoms`: the `frag-atoms/1` of a request (which atoms explain each matched peak), the body of the `frag_atoms` export of the `msngrafo`
/// `.wasm` and of `mzlab-cli mol frag-atoms`. `p` = `{request}`, the request as text.
pub(crate) fn frag_atoms(p: &Value) -> Result<Answer> {
    text(mzlab_feat::chem::peak_atoms::frag_atoms_json(
        p["request"].as_str().unwrap_or(""),
    )?)
}

/// `zip` / `unzip` of «Export my data» and «Import my data»: the packed entries in, the stored ZIP out, or back
/// (`mzlab_core::zip`, the body of the engine's `zip` and `unzip` exports). The bytes travel as the body of the request and of the answer.
/// A failure is the text the engine's export throws.
pub(crate) fn zip(op: &str, body: &[u8]) -> std::result::Result<Vec<u8>, String> {
    if op == "unzip" {
        mzlab_core::zip::unzip_packed(body)
    } else {
        mzlab_core::zip::zip_packed(body)
    }
}

#[cfg(test)]
#[path = "rpc_peaks_tests.rs"]
mod tests;
