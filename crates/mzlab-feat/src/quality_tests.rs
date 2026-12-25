//! Tests of the peak quality (`quality.rs`).

use super::*;

fn gauss(n: usize, c: f64, s: f64, h: f64) -> Vec<f64> {
    (0..n)
        .map(|i| h * libm::exp(-((i as f64 - c).powi(2)) / (2.0 * s * s)))
        .collect()
}

#[test]
fn bell_is_good() {
    let y = gauss(60, 30.0, 3.0, 1e6);
    let rt: Vec<f64> = (0..60).map(|i| i as f64 * 0.01).collect();
    let (snr, shape, fwhm, asym, gaps) = measure(&rt, &y, 20, 40, 2e4);
    assert!(shape > 0.98, "shape {shape}");
    assert!((fwhm - 2.3548 * 3.0).abs() < 0.3, "fwhm {fwhm}");
    assert!(snr > 100.0 && gaps == 0);
    assert!((asym - 1.0).abs() < 0.1, "asym {asym}");
}

#[test]
fn two_spikes_have_gaps_and_no_bell_shape() {
    // fixed size: a 40-point trace of a test
    let mut y = vec![0.0; 40];
    for (i, v) in [(10, 9e5), (25, 8.8e5)] {
        y[i] = v;
    }
    let rt: Vec<f64> = (0..40).map(|i| i as f64 * 0.01).collect();
    let (_, shape, _, _, gaps) = measure(&rt, &y, 9, 26, 2e4);
    assert!(shape < 0.8, "shape {shape}");
    assert_eq!(gaps, 16);
}
