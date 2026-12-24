use super::*;

const ONE: Made = Made { scans: 1, ppm: 0.0 };

/// A TOF-like axis: the spacing grows with the square root of m/z.
fn axis(from: f64, n: usize) -> Vec<f64> {
    let r = from.sqrt();
    (0..n).map(|i| (r + 2e-4 * i as f64).powi(2)).collect()
}
fn peak(mz: &[f64], at: f64, fwhm: f64, h: f64) -> Vec<f64> {
    mz.iter()
        .map(|m| h * (-4.0 * std::f64::consts::LN_2 * ((m - at) / fwhm).powi(2)).exp())
        .collect()
}

#[test]
fn a_peak_at_high_mz_has_no_zero_inside_and_one_on_each_side() {
    // shortest gap at m/z 100; at m/z 900 the points are three times further apart
    let (mut mz, mut y) = (axis(100.0, 9), vec![5.0; 9]);
    let high = axis(900.0, 9);
    y.extend(peak(&high, high[4], 0.04, 1000.0));
    mz.extend(&high);
    let step = mz[1] - mz[0];
    let (lm, ly) = hr_zeros(&mz, &y, step, ONE);
    assert_eq!(lm.len(), mz.len() + 2, "{lm:?}");
    let zeros: Vec<f64> = lm
        .iter()
        .zip(&ly)
        .filter(|(_, v)| **v == 0.0)
        .map(|(m, _)| *m)
        .collect();
    assert!(
        zeros[0] > mz[8] && zeros[0] < 100.1 && zeros[1] < high[0] && zeros[1] > 899.9,
        "{zeros:?}"
    );
    let (pm, py) = hr_peaks(&mz, &y, step, ONE, 0.01);
    assert_eq!(py, [1000.0]);
    assert!((pm[0] - high[4]).abs() < 1e-3, "{pm:?}");
}

#[test]
fn two_ions_of_one_nominal_mass_are_two_peaks_with_the_height_of_the_line() {
    let mz = axis(500.05, 40);
    let (a, b) = (
        peak(&mz, 500.10, 0.03, 800.0),
        peak(&mz, 500.25, 0.03, 300.0),
    );
    let y: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a + b).collect();
    let (pm, py) = hr_peaks(&mz, &y, 0.0, ONE, 0.002);
    assert_eq!(pm.len(), 2, "{pm:?}");
    assert!(
        (pm[0] - 500.10).abs() < 2e-3 && (pm[1] - 500.25).abs() < 2e-3,
        "{pm:?}"
    );
    assert_eq!(py[0], y.iter().copied().fold(0.0, f64::max));
}

#[test]
fn single_points_far_apart_are_peaks_of_their_own_with_a_zero_on_each_side() {
    let (mz, y) = ([200.0, 200.3, 200.9, 201.4], [3.0, 1.0, 2.0, 4.0]);
    let (lm, ly) = hr_zeros(&mz, &y, 0.004, ONE);
    assert_eq!(lm.len(), 4 + 6);
    assert!(ly.windows(2).all(|w| w[0] == 0.0 || w[1] == 0.0), "{ly:?}");
    assert_eq!(hr_peaks(&mz, &y, 0.004, ONE, 0.0).1, y);
}

// the scans of an Orbitrap move by a fraction of a point: their mean has teeth, not peaks
#[test]
fn the_teeth_of_a_mean_of_scans_are_one_peak() {
    let one: Vec<f64> = (0..12).map(|i| 400.0 + 0.002 * f64::from(i)).collect();
    let (mut mz, mut y) = (vec![], vec![]);
    for (m, h) in one.iter().zip(peak(&one, one[6], 0.008, 900.0)) {
        mz.extend([*m, m + 0.0006]);
        y.extend([h, h / 9.0]);
    }
    assert!(hr_peaks(&mz, &y, 0.0005, ONE, 0.002).0.len() > 1);
    assert_eq!(
        hr_peaks(&mz, &y, 0.0005, Made { scans: 2, ppm: 5.0 }, 0.002)
            .0
            .len(),
        1
    );
}

// a TOF that counts ions: the noise of a few counts makes valleys that are not there
#[test]
fn the_noise_of_a_few_counts_does_not_split_a_peak() {
    let mz: Vec<f64> = (0..9).map(|i| 800.0 + 0.012 * f64::from(i)).collect();
    let y = [6.0, 14.0, 30.0, 14.0, 29.0, 31.0, 13.0, 12.0, 4.0];
    assert_eq!(hr_peaks(&mz, &y, 0.0, ONE, 0.002).0.len(), 1);
    // the same shape with a hundred times the counts, or in values that are no counts, is two tops
    let more: Vec<f64> = y.iter().map(|v| v * 100.0).collect();
    assert_eq!(hr_peaks(&mz, &more, 0.0, ONE, 0.002).0.len(), 2);
    let scaled: Vec<f64> = y.iter().map(|v| v * 0.137).collect();
    assert_eq!(hr_peaks(&mz, &scaled, 0.0, ONE, 0.002).0.len(), 2);
    // the mean of ten scans of those counts
    let mean: Vec<f64> = y.iter().map(|v| v / 10.0).collect();
    assert_eq!(
        hr_peaks(
            &mz,
            &mean,
            0.0,
            Made {
                scans: 10,
                ppm: 0.0
            },
            0.002
        )
        .0
        .len(),
        1
    );
}
