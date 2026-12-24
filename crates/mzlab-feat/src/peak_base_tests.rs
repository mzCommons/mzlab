//! `peak_base::area` on synthetic peaks of known area: with and without a background, sloped, cut by the file, tailed, on uneven scans and with noise.

use super::*;

/// Minutes between scans.
const DT: f64 = 0.01;

fn times(n: usize) -> Vec<f64> {
    (0..n).map(|i| i as f64 * DT).collect()
}

/// A Gaussian of height `h` and width `s` (scans) at scan `c`.
fn bell(n: usize, c: f64, s: f64, h: f64) -> Vec<f64> {
    (0..n)
        .map(|i| h * libm::exp(-((i as f64 - c).powi(2)) / (2.0 * s * s)))
        .collect()
}

/// Its area, counts x seconds.
fn truth(s: f64, h: f64) -> f64 {
    h * s * (2.0 * core::f64::consts::PI).sqrt() * DT * 60.0
}

/// Uniform noise of half width `w`, the same at every run.
fn hiss(n: usize, w: f64) -> Vec<f64> {
    let mut seed = 7u64;
    (0..n)
        .map(|_| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            w * (2.0 * ((seed >> 11) as f64 / (1u64 << 53) as f64) - 1.0)
        })
        .collect()
}

fn plus(y: &[f64], add: impl Fn(usize) -> f64) -> Vec<f64> {
    y.iter().enumerate().map(|(i, v)| v + add(i)).collect()
}

fn near(got: f64, want: f64, share: f64) {
    assert!((got / want - 1.0).abs() <= share, "{got} against {want}");
}

#[test]
fn a_constant_background_does_not_change_the_area() {
    let (rt, y) = (times(100), bell(100, 50.0, 4.0, 1e5));
    let clean = area(&rt, &y, (30, 70), DT * 60.0);
    near(clean, truth(4.0, 1e5), 0.02);
    for level in [1e3, 1e5, 1e7] {
        near(
            area(&rt, &plus(&y, |_| level), (30, 70), DT * 60.0),
            clean,
            1e-6,
        );
    }
}

#[test]
fn a_sloped_background_stays_out_of_the_area() {
    let (rt, y) = (times(100), bell(100, 50.0, 4.0, 1e5));
    let sloped = plus(&y, |i| 2e4 + 300.0 * i as f64);
    near(
        area(&rt, &sloped, (30, 70), DT * 60.0),
        truth(4.0, 1e5),
        0.05,
    );
}

/// The edges of a weak row run along the background: the area does not grow with them.
#[test]
fn wider_edges_give_the_same_area_on_a_noisy_background() {
    let n = 200;
    let (rt, e) = (times(n), hiss(n, 1e3));
    let y = plus(&bell(n, 100.0, 4.0, 2e4), |i| 1e4 + e[i]);
    let narrow = area(&rt, &y, (85, 115), DT * 60.0);
    let wide = area(&rt, &y, (40, 160), DT * 60.0);
    near(narrow, truth(4.0, 2e4), 0.12);
    near(wide, truth(4.0, 2e4), 0.12);
    // down to zero the wide row is mostly background
    assert!(trapezoid(&rt[40..=160], &y[40..=160], 0.6) > 3.0 * wide);
}

/// The file starts or ends on the peak: that side has no background of its own and takes the one of the other side, not the height of the cut.
#[test]
fn a_peak_cut_by_the_file_keeps_the_area_it_shows() {
    let rt = times(60);
    let flat = 5e3;
    let start = plus(&bell(60, 2.0, 4.0, 1e5), |_| flat);
    let shown = trapezoid(&rt[0..=20], &bell(60, 2.0, 4.0, 1e5)[0..=20], 0.6);
    near(area(&rt, &start, (0, 25), 0.6), shown, 0.03);
    let end: Vec<f64> = start.iter().rev().copied().collect();
    near(area(&rt, &end, (34, 59), 0.6), shown, 0.03);
}

/// A neighbour beside the edge is not background: the base there is the one of the free side.
#[test]
fn a_neighbour_beyond_the_edge_does_not_raise_the_base() {
    let n = 120;
    let (one, two) = (bell(n, 50.0, 4.0, 1e5), bell(n, 75.0, 4.0, 1e6));
    let y = plus(&one, |i| two[i]);
    near(area(&times(n), &y, (35, 61), 0.6), truth(4.0, 1e5), 0.03);
}

/// Fused peaks cut at the valley keep their areas, on a background or not: a line from the valley would halve them.
#[test]
fn fused_peaks_are_cut_at_the_valley_down_to_their_common_background() {
    let n = 160;
    let (a, b, c) = (
        bell(n, 60.0, 4.0, 1e5),
        bell(n, 72.0, 4.0, 8e4),
        bell(n, 84.0, 4.0, 1e5),
    );
    let e = hiss(n, 500.0);
    for level in [0.0, 5e4] {
        let two = plus(&a, |i| b[i] + level + e[i]);
        near(area(&times(n), &two, (40, 66), 0.6), truth(4.0, 1e5), 0.06);
        near(area(&times(n), &two, (66, 92), 0.6), truth(4.0, 8e4), 0.06);
        // the middle one has a neighbour on both sides and the trace ends on their slopes: up to a fifth short (from the valleys it was three quarters)
        let three = plus(&two, |i| c[i]);
        near(area(&times(n), &three, (66, 78), 0.6), truth(4.0, 8e4), 0.2);
    }
}

/// Counting noise that grows with the signal must not decide between a cut and a foot: whatever its draw, two or three close peaks keep their areas.
/// With the test of the rise alone one of two halved in most of the draws, and the middle one of three fell to a tenth.
#[test]
fn the_noise_does_not_decide_the_base_of_fused_peaks() {
    let n = 160;
    let one = bell(n, 60.0, 4.0, 1e5);
    let (near_by, left, right) = (
        bell(n, 71.0, 4.0, 1e5),
        bell(n, 48.0, 4.0, 1e5),
        bell(n, 72.0, 4.0, 1e5),
    );
    let two = plus(&one, |i| near_by[i]);
    let three = plus(&one, |i| left[i] + right[i]);
    let e = hiss(40 * n, 0.15);
    for draw in 0..40 {
        let noisy = |y: &[f64]| plus(y, |i| y[i] * e[draw * n + i] + 2e3);
        let got = area(&times(n), &noisy(&two), (45, 65), 0.6);
        near(got, truth(4.0, 1e5), 0.2);
        let got = area(&times(n), &noisy(&three), (54, 66), 0.6);
        near(got, truth(4.0, 1e5), 0.25);
    }
}

/// Where there is only noise on a background that climbs, as in the cell filled for an ion a file does not have, the climb is not an area.
#[test]
fn noise_on_a_climbing_background_is_not_a_cut_peak() {
    let n = 120;
    let e = hiss(40 * n, 2e4);
    let climb = |i: usize| 1e5 * (1.0 + (i as f64 - 30.0).clamp(0.0, 60.0) / 60.0);
    let mut got: Vec<f64> = (0..40)
        .map(|draw| {
            let y: Vec<f64> = (0..n).map(|i| climb(i) + e[draw * n + i]).collect();
            area(&times(n), &y, (45, 75), 0.6)
        })
        .collect();
    let zero = 1e5 * 1.5 * 30.0 * 0.6;
    assert!(median(&mut got) < 0.02 * zero, "{}", median(&mut got));
}

#[test]
fn uneven_scans_keep_the_area_and_the_background_out() {
    let mut rt = vec![0.0];
    while rt.len() < 120 {
        let t = *rt.last().unwrap();
        rt.push(
            t + if (t - 0.6f64).abs() < 0.05 {
                0.02
            } else {
                0.01
            },
        );
    }
    let y: Vec<f64> = rt
        .iter()
        .map(|t| 1e5 * libm::exp(-((t - 0.6) / 0.04).powi(2) / 2.0) + 3e4 + 1e4 * t)
        .collect();
    let want = 1e5 * 0.04 * (2.0 * core::f64::consts::PI).sqrt() * 60.0;
    near(area(&rt, &y, (40, 80), 0.6), want, 0.03);
}

#[test]
fn nothing_above_the_background_is_zero_and_one_scan_counts_once() {
    let rt = times(40);
    assert_eq!(area(&rt, &[5e3; 40], (10, 30), 0.6), 0.0);
    let mut y = vec![0.0; 40];
    y[20] = 100.0;
    assert_eq!(area(&rt[..1], &[7.0], (0, 0), 0.6), 0.0);
    assert!(area(&rt, &y, (20, 20), 0.6) > 0.0);
}

/// The means taken once around the peak are those of the whole trace wherever a round reads them, also at the ends of the file.
#[test]
fn the_means_kept_are_those_of_the_whole_trace() {
    let y = hiss(80, 1.0);
    for (lo, hi) in [(0, 4), (3, 9), (14, 40), (30, 50), (60, 79), (0, 79)] {
        let around = Around::new(&y, lo, hi, 1.0);
        for i in lo.saturating_sub(BESIDE)..(hi + 1 + BESIDE).min(y.len()) {
            assert_eq!(
                around.mean(i).to_bits(),
                mean_around(&y, i).to_bits(),
                "{lo}..{hi} {i}"
            );
        }
    }
}
