//! The width of invented Gaussian peaks, measured back.

use super::*;

/// Points of Gaussian peaks of `fwhm` ppm at `centres`, one every fifth of the width, with the zeros left out.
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
fn the_half_window_is_the_width_of_the_peaks() {
    let centres = [200.1, 250.2, 300.3, 350.4, 400.5, 450.6];
    for fwhm in [20.0, 33.0, 60.0] {
        let scans = Scans::from([(0, profile(&centres, fwhm))]);
        let h = half_of(&scans).unwrap();
        assert!((h - fwhm).abs() <= fwhm * 0.06 + 1.0, "{h} against {fwhm}");
    }
}

#[test]
fn too_few_peaks_or_lone_points_give_no_measure() {
    let two = Scans::from([(0, profile(&[200.0, 300.0], 30.0))]);
    assert_eq!(half_of(&two), None);
    let sticks: Vec<(f64, f64)> = (0..20)
        .flat_map(|k| {
            let m = 100.0 + f64::from(k);
            [(m - 0.001, 0.0), (m, 50.0), (m + 0.001, 0.0)]
        })
        .collect();
    assert_eq!(half_of(&Scans::from([(0, sticks)])), None);
}
