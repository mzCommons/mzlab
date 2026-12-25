//! Labels of the main peaks of a chromatogram for the page (etichette-picchi.js through qualita.js): wasm-bindgen wrappers of `mzlab_core::peakq::page_kernels`
//! (`peak_labels`), one body with the app's `rpc` op `peaks`.

use wasm_bindgen::prelude::*;

/// The peaks of a trace that deserve a label into `out` (`page_kernels::label_peaks`); returns how many fit.
#[wasm_bindgen]
pub fn label_peaks(
    rt: &[f64],
    y: &[f64],
    max_n: u32,
    rel_min: f64,
    snr_min: f64,
    skip_ends: bool,
    out: &mut [f64],
) -> u32 {
    mzlab_core::peakq::page_kernels::label_peaks(rt, y, max_n, rel_min, snr_min, skip_ends, out)
}
