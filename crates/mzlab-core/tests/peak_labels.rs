//! Labels of the main peaks: a synthetic TIC with three peaks (RT and apex), a UV spectrum with two maxima at different wavelengths, the base peak of an MS scan.

use mzlab_core::peak_labels::{main_peak, select};

fn gauss(t: f64, c: f64, w: f64, h: f64) -> f64 {
    h * (-((t - c) / w).powi(2) / 2.0).exp()
}

fn trace(centers: &[(f64, f64)]) -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..600).map(|i| i as f64 * 0.02).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            20.0 + (i % 7) as f64
                + centers
                    .iter()
                    .map(|&(c, h)| gauss(t, c, 0.12, h))
                    .sum::<f64>()
        })
        .collect();
    (rt, y)
}

#[test]
fn tic_with_three_peaks_labels_each_apex() {
    let (rt, y) = trace(&[(3.0, 5000.0), (6.0, 20000.0), (9.0, 8000.0)]);
    let l = select(&rt, &y, 8, 0.05, 5.0, false);
    assert_eq!(l.len(), 3);
    for (lab, c) in l.iter().zip([3.0, 6.0, 9.0]) {
        assert!((lab.rt - c).abs() < 0.05, "{} vs {}", lab.rt, c);
    }
    assert!(l[0].apex_i < l[1].apex_i && l[1].apex_i < l[2].apex_i);
}

#[test]
fn the_count_and_the_relative_threshold_limit_the_labels() {
    let (rt, y) = trace(&[(3.0, 500.0), (6.0, 20000.0), (9.0, 8000.0)]);
    assert_eq!(
        select(&rt, &y, 8, 0.05, 5.0, false).len(),
        2,
        "the 2.5 % peak is under the relative threshold"
    );
    let one = select(&rt, &y, 1, 0.05, 5.0, false);
    assert_eq!(one.len(), 1);
    assert!((one[0].rt - 6.0).abs() < 0.05, "the tallest is kept");
    assert!(select(&rt, &y, 0, 0.05, 5.0, false).is_empty());
}

#[test]
fn a_flat_noise_trace_has_no_label() {
    let rt: Vec<f64> = (0..300).map(|i| i as f64 * 0.02).collect();
    let mut seed = 12345u64;
    let y: Vec<f64> = (0..300)
        .map(|_| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            100.0 + (seed >> 33) as f64 / (1u64 << 31) as f64 * 4.0
        })
        .collect();
    assert!(select(&rt, &y, 8, 0.05, 5.0, false).is_empty());
}

#[test]
fn uv_spectrum_maximum_is_the_tallest_wavelength() {
    let nm: Vec<f64> = (0..200).map(|i| 200.0 + i as f64 * 2.0).collect();
    let a: Vec<f64> = nm
        .iter()
        .map(|&w| gauss(w, 254.0, 12.0, 80.0) + gauss(w, 330.0, 15.0, 30.0))
        .collect();
    let (w, v) = main_peak(&nm, &a, true).unwrap();
    assert!((w - 254.0).abs() < 1.0 && (v - 80.0).abs() < 1.0);
    let b: Vec<f64> = nm
        .iter()
        .map(|&w| gauss(w, 254.0, 12.0, 30.0) + gauss(w, 330.0, 15.0, 80.0))
        .collect();
    let (w2, _) = main_peak(&nm, &b, true).unwrap();
    assert!(
        (w2 - 330.0).abs() < 1.0,
        "a second trace has its maximum elsewhere: {w2}"
    );
}

#[test]
fn ms_base_peak_is_not_refined() {
    let (mz, i) = main_peak(&[100.1, 301.14, 450.2], &[10.0, 900.0, 40.0], false).unwrap();
    assert_eq!((mz, i), (301.14, 900.0));
    assert!(main_peak(&[1.0, 2.0], &[0.0, -1.0], false).is_none());
    assert!(main_peak(&[], &[], true).is_none());
}

fn run(minutes: f64, centers: &[(f64, f64)]) -> (Vec<f64>, Vec<f64>) {
    let n = (minutes / 0.02) as usize;
    let rt: Vec<f64> = (0..n).map(|i| i as f64 * 0.02).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            20.0 + (i % 7) as f64
                + centers
                    .iter()
                    .map(|&(c, h)| gauss(t, c, 0.12, h))
                    .sum::<f64>()
        })
        .collect();
    (rt, y)
}

#[test]
fn solvent_front_and_end_of_a_long_run_are_not_labelled() {
    let (rt, y) = run(20.0, &[(2.4, 9000.0), (14.3, 6000.0), (18.4, 9000.0)]);
    let l = select(&rt, &y, 8, 0.05, 5.0, true);
    assert_eq!(l.len(), 1, "{l:?}");
    assert!((l[0].rt - 14.3).abs() < 0.05);
    assert_eq!(
        select(&rt, &y, 8, 0.05, 5.0, false).len(),
        3,
        "a spectrum keeps every peak"
    );
}

#[test]
fn a_short_run_keeps_a_useful_zone() {
    // 4 min: skip 0.6 min at the start and 1 min at the end, not 3 and 5
    let (rt, y) = run(4.0, &[(0.3, 9000.0), (2.0, 5000.0), (3.6, 9000.0)]);
    let l = select(&rt, &y, 8, 0.05, 5.0, true);
    assert_eq!(l.len(), 1, "{l:?}");
    assert!((l[0].rt - 2.0).abs() < 0.05);
}

#[test]
fn a_huge_solvent_peak_does_not_hide_the_real_ones_by_rel_min() {
    let (rt, y) = run(20.0, &[(1.0, 100_000.0), (8.0, 3000.0), (12.0, 2000.0)]);
    let l = select(&rt, &y, 8, 0.05, 5.0, true);
    assert!(l.iter().all(|x| x.rt >= 3.0), "{l:?}");
    for c in [8.0, 12.0] {
        assert!(
            l.iter().any(|x| (x.rt - c).abs() < 0.05),
            "{c} min is labelled: {l:?}"
        );
    }
}

#[test]
fn everything_out_of_the_zones_gives_no_label() {
    let (rt, y) = run(20.0, &[(1.0, 9000.0), (19.0, 9000.0)]);
    assert!(select(&rt, &y, 8, 0.05, 5.0, true).is_empty());
}

/// A deterministic noise in [-1, 1].
fn noise(i: usize) -> f64 {
    let mut s = (i as u64 + 1)
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    s ^= s >> 29;
    ((s >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
}

/// A TIC of 15 min sampled every 0.25 s on a high baseline with one broad peak near 5.65 min whose top is jittered (noise + a shoulder).
fn jittered(step: f64, sigma: f64, jitter: f64) -> (Vec<f64>, Vec<f64>) {
    let n = (15.0 / step) as usize;
    let rt: Vec<f64> = (0..n).map(|i| i as f64 * step).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            5e8 + gauss(t, 5.66, sigma, 6e8)
                + gauss(t, 5.60, sigma * 0.5, 1.5e8)
                + jitter * noise(i)
        })
        .collect();
    (rt, y)
}

#[test]
fn one_broad_noisy_peak_gets_one_label() {
    for (step, sigma, jitter) in [
        (0.0042, 0.05, 2e7),
        (0.0042, 0.08, 4e7),
        (0.002, 0.05, 3e7),
        (0.0042, 0.05, 6e7),
    ] {
        let (rt, y) = jittered(step, sigma, jitter);
        let l = select(&rt, &y, 12, 0.05, 5.0, true);
        let near: Vec<f64> = l
            .iter()
            .filter(|l| (l.rt - 5.65).abs() < 0.3)
            .map(|l| l.rt)
            .collect();
        assert_eq!(
            near.len(),
            1,
            "step {step} sigma {sigma} jitter {jitter}: {near:?}"
        );
    }
}

#[test]
fn two_real_peaks_keep_their_labels() {
    let rt: Vec<f64> = (0..3571).map(|i| i as f64 * 0.0042).collect();
    let y: Vec<f64> = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| 5e8 + gauss(t, 5.6, 0.03, 6e8) + gauss(t, 5.9, 0.03, 5e8) + 2e7 * noise(i))
        .collect();
    let l = select(&rt, &y, 12, 0.05, 5.0, true);
    assert_eq!(l.len(), 2, "{l:?}");
}

#[test]
fn a_ripple_shallower_than_the_noise_is_not_a_second_peak() {
    // ±20 % of the peak on the top of a +4.5e8 peak over 5e8: the ripple on the rising flank dips to 84 % of its apex, under the noise
    let rt: Vec<f64> = (0..3571).map(|i| i as f64 * 0.0042).collect();
    let y: Vec<f64> = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| 5e8 + gauss(t, 5.63, 0.06, 4.5e8) + 1e8 * noise(i + 200_000))
        .collect();
    let l = select(&rt, &y, 12, 0.05, 5.0, true);
    let near: Vec<f64> = l
        .iter()
        .filter(|l| (l.rt - 5.63).abs() < 0.4)
        .map(|l| l.rt)
        .collect();
    assert_eq!(near.len(), 1, "{near:?}");
}

/// 15 min TIC every 0.0037 min on a 6.9e8 baseline with `peak` added and `amp` relative point-to-point noise (proportional to the intensity, as in a Thermo TIC).
fn noisy_tic(amp: f64, seed: usize, peak: impl Fn(f64) -> f64) -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..4054).map(|i| i as f64 * 0.0037).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| (6.9e8 + peak(t)) * (1.0 + amp * noise(i + 10_000 * seed)))
        .collect();
    (rt, y)
}

#[test]
fn a_broad_peak_on_a_noisy_baseline_gets_one_label() {
    // FWHM ~0.2 min, 6-8 % noise proportional to the intensity: the ripples on the top dip to ~80 % of their apex, 4x the noise, 0.03 min apart
    for amp in [0.06, 0.08] {
        for seed in 0..12 {
            let (rt, y) = noisy_tic(amp, seed, |t| 4.2e8 * (-((t - 5.65) / 0.09).powi(2)).exp());
            let l = select(&rt, &y, 12, 0.05, 5.0, true);
            let near: Vec<f64> = l
                .iter()
                .filter(|l| (l.rt - 5.65).abs() < 0.3)
                .map(|l| l.rt)
                .collect();
            assert_eq!(near.len(), 1, "amp {amp} seed {seed}: {near:?}");
        }
    }
}

#[test]
fn two_resolved_peaks_on_a_noisy_baseline_keep_both_labels() {
    // 0.15 min apart, FWHM 0.07 min: a real valley down to the baseline
    for seed in 0..8 {
        let (rt, y) = noisy_tic(0.03, seed, |t| {
            gauss(t, 5.55, 0.03, 4.5e8) + gauss(t, 5.70, 0.03, 4.0e8)
        });
        let l = select(&rt, &y, 12, 0.05, 5.0, true);
        assert_eq!(l.len(), 2, "seed {seed}: {l:?}");
    }
}

#[test]
fn a_broad_small_peak_beside_a_tall_narrow_one_gets_one_label_at_its_apex() {
    // The smoothing follows the width of each peak, not that of the tallest: with the narrow peak's window the ripple of the broad small
    // peak left three detector maxima (7.36, 7.52, 7.59) and its apex had no prominence, so it got no label or several.
    for step in [0.005, 0.01, 0.02] {
        for (sw, hs) in [(0.06, 3e3), (0.15, 3e3), (0.15, 1e3), (0.25, 1.5e3)] {
            for seed in 0..20 {
                let n = (15.0 / step) as usize;
                let rt: Vec<f64> = (0..n).map(|i| i as f64 * step).collect();
                let y: Vec<f64> = rt
                    .iter()
                    .enumerate()
                    .map(|(i, &t)| {
                        1e3 + 250.0 * noise(i + 7777 * seed)
                            + gauss(t, 7.5, sw, hs)
                            + gauss(t, 9.3, 0.04, 5e5)
                    })
                    .collect();
                let l = select(&rt, &y, 12, 0.002, 3.0, true);
                let near: Vec<f64> = l
                    .iter()
                    .filter(|l| (l.rt - 7.5).abs() < 0.5)
                    .map(|l| l.rt)
                    .collect();
                assert_eq!(
                    near.len(),
                    1,
                    "step {step} sw {sw} h {hs} seed {seed}: {near:?}"
                );
                assert!(
                    (near[0] - 7.5).abs() < 1.5 * sw,
                    "apex {} too far from 7.5",
                    near[0]
                );
                let big: Vec<f64> = l
                    .iter()
                    .filter(|l| (l.rt - 9.3).abs() < 0.3)
                    .map(|l| l.rt)
                    .collect();
                assert_eq!(big.len(), 1);
            }
        }
    }
}

#[test]
fn the_label_of_a_tailing_peak_is_at_its_highest_drawn_point() {
    // a sharp front and a long rippled tail: the smoothed top falls later than the real one, and the label then named another time than the cursor
    let rt: Vec<f64> = (0..3571).map(|i| i as f64 * 0.0042).collect();
    let y: Vec<f64> = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let (w, ripple) = if t < 6.3 { (0.015, 0.0) } else { (0.12, 0.06) };
            1e6 + gauss(t, 6.3, w, 5e7) * (1.0 - ripple * noise(i).abs())
        })
        .collect();
    let top = (0..y.len()).fold(0, |b, i| if y[i] > y[b] { i } else { b });
    let l = select(&rt, &y, 12, 0.05, 5.0, true);
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(l[0].apex_i, top, "{} vs {}", l[0].rt, rt[top]);
}

#[test]
fn a_label_does_not_climb_a_taller_neighbour() {
    let rt: Vec<f64> = (0..3571).map(|i| i as f64 * 0.0042).collect();
    let y: Vec<f64> = rt
        .iter()
        .map(|&t| 1e6 + gauss(t, 6.0, 0.03, 9e7) + gauss(t, 6.2, 0.03, 2e7))
        .collect();
    let l = select(&rt, &y, 12, 0.05, 5.0, true);
    assert_eq!(l.len(), 2, "{l:?}");
    assert!((l[1].rt - 6.2).abs() < 0.01, "{}", l[1].rt);
}

/// A long run of short cycles: thousands of peaks of nearly the same height, one every 61 scans.
fn cycles(scans: usize) -> (Vec<f64>, Vec<f64>) {
    let y = (0..scans)
        .map(|i| {
            let h = 1e6 * (1.0 + 0.1 * noise(i / 61));
            500.0 + gauss((i % 61) as f64, 30.0, 6.0, h)
        })
        .collect();
    ((0..scans).map(|i| i as f64 * 1e-4).collect(), y)
}

#[test]
fn thousands_of_equal_peaks_are_labelled_in_a_moment() {
    let (rt, y) = cycles(400_000);
    let t = std::time::Instant::now();
    let l = select(&rt, &y, 12, 0.05, 5.0, true);
    assert_eq!(l.len(), 12);
    // with every peak compared with every other one this never ended; the bound is wide for a slow debug build
    assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
}
