//! The peak kernels of the page (`mzlab_core::peakq::page_kernels`), on arrays the page gives and receives.

use wasm_bindgen::prelude::*;

/// Numbers per peak written by `detect_peaks` (`mzlab_core::peakq::page_kernels`, one body with the app's `rpc` op `peaks`).
pub use mzlab_core::peakq::page_kernels::PEAK_FIELDS;

/// Peaks of a trace into `out` as records of `PEAK_FIELDS` numbers (`page_kernels::detect_peaks`); returns how many were written.
#[wasm_bindgen]
pub fn detect_peaks(rt: &[f64], y: &[f64], mode: u8, out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::detect_peaks(rt, y, mode, out)
}

/// The one-click integration of high-resolution traces into `out` (`page_kernels::auto_integrate`); returns how many peaks were written.
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn auto_integrate(
    rt: &[f64],
    y: &[f64],
    x0: f64,
    x1: f64,
    smooth: u32,
    snr: f64,
    area_unit: f64,
    out: &mut [f64],
) -> u32 {
    mzlab_core::peakq::page_kernels::auto_integrate(rt, y, x0, x1, smooth, snr, area_unit, out)
}

/// Limits of the low-resolution peak at `at` into `out[0..2]` (`page_kernels::lr_edges`); 2, or 0.
#[wasm_bindgen]
pub fn lr_edges(rt: &[f64], y: &[f64], at: f64, mrm: bool, params: &[f64], out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::lr_edges(rt, y, at, mrm, params, out)
}

/// Quality of the peak between `lo` and `hi` into `out[0..3]` (`page_kernels::peak_quality`); 3, or 0.
#[wasm_bindgen]
pub fn peak_quality(rt: &[f64], y: &[f64], lo: u32, hi: u32, out: &mut [f64]) -> u32 {
    mzlab_core::peakq::page_kernels::peak_quality(rt, y, lo, hi, out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn auto_integrate_is_the_core_result() {
        // three Gaussians on a flat baseline; the rows written are those of mzlab-core, and a short buffer keeps the first ones
        use mzlab_core::peakq_auto::{auto_integrate, AutoParams};
        let rt: Vec<f64> = (0..400).map(|i| f64::from(i) * 0.015).collect();
        let g = |t: f64, c: f64, h: f64| h * (-((t - c) / 0.05).powi(2) / 2.0).exp();
        let y: Vec<f64> = rt
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                g(t, 1.0, 8.0e4)
                    + g(t, 2.5, 2.0e4)
                    + g(t, 4.5, 1.0e5)
                    + 500.0
                    + f64::from(i as u32 % 7) * 20.0
            })
            .collect();
        let core = auto_integrate(&rt, &y, 0.0, 6.0, AutoParams::default());
        assert_eq!(core.len(), 3);
        let row = |f: f64| {
            move |k: &mzlab_core::peakq_auto::AutoPeak| {
                vec![k.lo as f64, k.hi as f64, k.base_lo, k.base_hi, k.area * f]
            }
        };
        let mut out = vec![0.0; 5 * 64];
        // counts x s by default (area_unit 0), counts x min when asked (1)
        let n = super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 0.0, &mut out) as usize;
        assert_eq!(
            out[..5 * n].to_vec(),
            core.iter().flat_map(row(60.0)).collect::<Vec<f64>>()
        );
        let m = super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 1.0, &mut out) as usize;
        assert_eq!(
            out[..5 * m].to_vec(),
            core.iter().flat_map(row(1.0)).collect::<Vec<f64>>()
        );
        let mut short = vec![0.0; 10];
        assert_eq!(
            super::auto_integrate(&rt, &y, 0.0, 6.0, 5, 5.0, 0.0, &mut short),
            2
        );
        assert_eq!(
            short,
            core[..2].iter().flat_map(row(60.0)).collect::<Vec<f64>>()
        );
    }
}
