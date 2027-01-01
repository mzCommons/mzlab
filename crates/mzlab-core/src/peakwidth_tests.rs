//! The width of invented Gaussian peaks, measured back.

use super::*;

/// Points of Gaussian peaks of `fwhm` ppm at `centres`, one every fifth of the width.
fn profile(centres: &[f64], fwhm: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &c in centres {
        let w = c * fwhm * 1e-6;
        for k in -8..=8 {
            let x = f64::from(k) * w / 5.0;
            let y = 1000.0 * (-4.0 * std::f64::consts::LN_2 * (x / w).powi(2)).exp();
            if y > 1.0 {
                out.push((c + x, y));
            }
        }
    }
    out
}

#[test]
fn the_width_of_clean_peaks_is_measured() {
    let centres = [200.1, 250.2, 300.3, 350.4, 400.5, 450.6];
    for fwhm in [20.0, 33.0, 60.0] {
        let w = slice_width(&Scans::from([(0, profile(&centres, fwhm))])).unwrap();
        assert!((w - fwhm).abs() <= fwhm * 0.06 + 1.0, "{w} against {fwhm}");
    }
}

#[test]
fn spikes_centroids_and_too_few_peaks_give_no_width() {
    let two = Scans::from([(0, profile(&[200.0, 300.0], 30.0))]);
    assert_eq!(slice_width(&two), None);
    // lone spikes between zeros, and sticks a fraction of a Da apart
    let spikes: Vec<(f64, f64)> = (0..20)
        .flat_map(|k| {
            let m = 100.0 + f64::from(k);
            [(m - 0.001, 0.0), (m, 50.0), (m + 0.001, 0.0)]
        })
        .collect();
    assert_eq!(slice_width(&Scans::from([(0, spikes)])), None);
    let sticks: Vec<(f64, f64)> = (0..40)
        .map(|k| {
            (
                100.0 + 0.3 * f64::from(k),
                if k % 2 == 0 { 40.0 } else { 90.0 },
            )
        })
        .collect();
    assert_eq!(slice_width(&Scans::from([(0, sticks)])), None);
}

#[test]
fn two_ions_half_resolved_are_not_one_wide_peak() {
    // 1.25 widths apart, the valley stays over half height: neither maximum has a width of its own
    let (a, w) = (300.0, 300.0 * 30e-6);
    let v: Vec<(f64, f64)> = (-10..=17)
        .map(|k| {
            let x = f64::from(k) * w / 5.0;
            let g = |c: f64| 1000.0 * (-4.0 * std::f64::consts::LN_2 * ((x - c) / w).powi(2)).exp();
            (a + x, g(0.0) + g(1.25 * w))
        })
        .collect();
    let mut with = profile(&[200.0, 250.0, 350.0], 30.0);
    with.extend(v);
    with.sort_by(|a, b| a.0.total_cmp(&b.0));
    let width = slice_width(&Scans::from([(0, with)])).unwrap();
    assert!((width - 30.0).abs() <= 3.0, "{width}");
}

#[test]
fn merged_peaks_do_not_set_the_width() {
    let mut widths = [61.0, 20.0, 62.0, 21.0, 63.0, 22.0, 64.0];
    assert_eq!(typical(&mut widths), 42.0);
    assert_eq!(typical(&mut [30.0, 33.0, 36.0]), 33.0);
}
