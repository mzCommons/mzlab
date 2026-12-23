//! `peak_area`, `window_end`, `lr_auto_integrate`, `noise_floor`, `trace_candidates`, `lr_click`, `hr_click` of the engine: wasm-bindgen wrappers of
//! `mzlab_core::peakq::page_kernels_text` (one body with the app's `rpc` op `peaks`; the bytes of `mzlab-cli peak area`, `peak window`, `peak auto-lr`,
//! `peak noise`, `peak edges --set click=1`, `peak auto --set click=1`), reached by the page through `peaks-worker.js` (`QUALITA`).

use mzlab_core::peakq::page_kernels_text as k;
use wasm_bindgen::prelude::*;

/// The area of the Data view between the times `a` and `b` against zero (`mode` 1), the line `line` = `[t0, y0, t1, y1]` (`mode` 2) or the line between
/// the edges of the window (`mode` 3, `manint::edges_json`): the JSON of `baseline::peak_area_json`, the bytes `mzlab-cli peak area` prints; empty for
/// any other mode or an empty trace.
#[wasm_bindgen]
pub fn peak_area(rt: &[f64], y: &[f64], a: f64, b: f64, mode: u32, line: &[f64]) -> String {
    k::peak_area(rt, y, a, b, mode, line)
}

/// The sample against procedural blanks (`ask` as in `page_kernels_text::blank_ratio`): the JSON of `blank_ratio::blank_ratio_json`, the bytes `mzlab-cli peak area --blank`
/// prints. The blanks are laid end to end in `brt`/`by`, `lens` = the points of each, `names` = the names joined by U+001F (the sample's first); empty when
/// they do not add up.
#[wasm_bindgen]
pub fn blank_ratio(
    rt: &[f64],
    y: &[f64],
    ask: &[f64],
    brt: &[f64],
    by: &[f64],
    lens: &[f64],
    names: &str,
) -> String {
    k::blank_ratio(rt, y, ask, brt, by, lens, names)
}

/// The point one end of the window goes to (`intwin::move_end_json`): `cur` that end, `other` the other one, `at` the pointer (NaN: move `step`
/// points, the keyboard), `lo`/`hi` the borders of the neighbouring integrations (NaN: none). Empty when no point is free.
#[wasm_bindgen]
pub fn window_end(
    rt: &[f64],
    cur: f64,
    other: f64,
    at: f64,
    step: i32,
    lo: f64,
    hi: f64,
) -> String {
    k::window_end(rt, cur, other, at, step, lo, hi)
}

/// Every peak of a low-resolution trace with its apex between `x0` and `x1` (min): the JSON of `peakq_lrauto::lr_auto_json`, the bytes
/// `mzlab-cli peak auto-lr` prints; `params` = the numbers of the dialog (`LrAutoParams::from_slice`), [6] the area unit, then the shape gates
/// [7] `min_half`, [8] `max_fwhm`, [9] `max_asym` (missing or NaN = off); "E" + `{"error_key","params"}` for a gate out of range (`err.peak.shapeGate`).
#[wasm_bindgen]
pub fn lr_auto_integrate(rt: &[f64], y: &[f64], x0: f64, x1: f64, params: &[f64]) -> String {
    k::lr_auto_integrate(rt, y, x0, x1, params)
}

/// The noise of the trace with a floor of one ion and the S/N of a peak (`ionstat::floor_json`, the bytes `mzlab-cli peak noise` prints):
/// `ask` = [from, to, peak start, peak end] (min, NaN = not given), `params` = [one_ion (NaN or < 0 auto, 0 off, cps), sd_weight, min_sn] and, for
/// the opt-in ion scale, [ions (> 0 on), scan type (1 ems, 2 epi, 3 q1, 4 sim, 5 other), fill_ms, dwell_ms, scan_s, step_da, mass_lo, mass_hi]
/// (`IonsAsk::from_slice`; a shorter slice is the cps scale alone);
/// "E" + `{"key"}` when no background point is left.
#[wasm_bindgen]
pub fn noise_floor(rt: &[f64], y: &[f64], ask: &[f64], params: &[f64]) -> String {
    k::noise_floor(rt, y, ask, params)
}

/// The chromatographic candidates of a small XIC (lens of the spectrum, XIC of the 2D map): `params` = [min_sn, min_points, max_gap], the JSON
/// `trace-candidates/1`, the bytes `mzlab-cli peak candidates` prints.
#[wasm_bindgen]
pub fn trace_candidates(rt: &[f64], y: &[f64], params: &[f64]) -> String {
    k::trace_candidates(rt, y, params)
}

/// `api/manauto`: every peak of every channel of every sample, found by the engine and grouped by time (`manint::auto_text`): `{"windows","log","groups",
/// "unmatched"}`; `params` is `{}` or the engine's numbers; "E" + JSON = the user's error. Here, not in `rotte`: `lr_auto_integrate` is already in this module.
#[wasm_bindgen]
pub fn manual_auto(files: &str, params: &str) -> String {
    match mzlab_core::manint::auto_text(files, params) {
        Ok(json) => json,
        Err(e) => format!("E{}", e.to_json()),
    }
}

/// The internal RT reference of the integrations table (`mzlab_core::manint_rtref`, `peak table --rt-ref`), here because `rtref::measure` already is:
/// the evidence of each sample for `spec` = `MZ@RT[:SPAN]`, the windows moved by it, and the table of `rotte` / `raw` with the column `rt_shift_min`.
/// "E" + JSON = the user's error.
#[wasm_bindgen]
pub fn manual_rtref(files: &str, spec: &str) -> String {
    mzlab_core::manint_rtref::evidence_text(files, spec)
        .unwrap_or_else(|e| format!("E{}", e.to_json()))
}

#[wasm_bindgen]
pub fn manual_rtref_windows(windows: &str, evidence: &str) -> String {
    mzlab_core::manint_rtref::windows_text(windows, evidence)
        .unwrap_or_else(|e| format!("E{}", e.to_json()))
}

#[wasm_bindgen]
pub fn manual_rtref_column(csv: &str, evidence: &str) -> String {
    mzlab_core::manint_rtref::column_text(csv, evidence)
        .unwrap_or_else(|e| format!("E{}", e.to_json()))
}

#[cfg(test)]
#[path = "peak_area_tests.rs"]
mod tests;

/// The click at `at` (min) on a low-resolution trace: the JSON of `peakq_click::Click::to_json`, the bytes `mzlab-cli peak edges --set click=1`
/// prints. `params` = the 5 numbers of the page dialog (`LrParams::from_dialog`), `guard` = [min_points, min_sn, reach, force 0|1]; empty when
/// either slice is short.
#[wasm_bindgen]
pub fn lr_click(
    rt: &[f64],
    y: &[f64],
    at: f64,
    mrm: bool,
    params: &[f64],
    guard: &[f64],
) -> String {
    k::lr_click(rt, y, at, mrm, params, guard)
}

/// The click on the stretch [x0, x1] (min) of a high-resolution trace: the JSON of `peakq_auto_click::HrClick::to_json`, the bytes
/// `mzlab-cli peak auto --set click=1` prints. `params` = [hr_smooth, hr_sn] of the page dialog (`AutoParams::from_dialog`), `guard` = the four
/// numbers of `lr_click` (reach unused); empty when either slice is short.
#[wasm_bindgen]
pub fn hr_click(rt: &[f64], y: &[f64], x0: f64, x1: f64, params: &[f64], guard: &[f64]) -> String {
    k::hr_click(rt, y, x0, x1, params, guard)
}
