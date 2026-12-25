//! `detect_full` on one invented run read at several rates (DETECT-DENSE-TRACE): the peaks and their areas are those of the run, not of the number
//! of points; a long run whose peaks have a few points each is searched as it is.

use mzlab_picchi::peaks::{detect_full, Params, Peak};

/// Centre (min), sigma (s), height.
const PEAKS: [(f64, f64, f64); 6] = [
    (4.0, 3.0, 100.0),
    (8.0, 5.0, 300.0),
    (12.0, 2.0, 50.0),
    (16.0, 8.0, 200.0),
    (20.0, 4.0, 80.0),
    (22.0, 1.5, 20.0),
];

fn trace(n: usize, minutes: f64, peaks: &[(f64, f64, f64)], noise: f64) -> (Vec<f64>, Vec<f64>) {
    let mut seed = 5u64;
    let t: Vec<f64> = (0..n).map(|i| minutes * i as f64 / n as f64).collect();
    let y = t
        .iter()
        .map(|x| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let r = (seed >> 33) as f64 / (1u64 << 30) as f64 - 1.0;
            let sum: f64 = peaks
                .iter()
                .map(|(c, s, h)| h * (-0.5 * ((x - c) * 60.0 / s).powi(2)).exp())
                .sum();
            20.0 + sum + noise * r
        })
        .collect();
    (t, y)
}

fn at<'a>(found: &'a [Peak], t: &[f64], c: f64) -> Vec<&'a Peak> {
    found
        .iter()
        .filter(|p| t[p.lo] <= c && c <= t[p.hi])
        .collect()
}

#[test]
fn the_areas_do_not_depend_on_the_points_per_peak() {
    let rates = [3_000, 5_000, 9_000, 12_000, 20_000, 60_000];
    for (n, noise) in rates.iter().flat_map(|&n| [(n, 0.15), (n, 1.4)]) {
        let (t, y) = trace(n, 25.0, &PEAKS, noise);
        let d = detect_full(&t, &y, Params::default());
        assert_eq!((d.yc.len(), d.ys.len()), (n, n));
        // the noise is the one of a point, not of a mean: 1 / sqrt(3) of the range for this uniform one
        let ratio = d.noise / noise;
        assert!((0.4..0.8).contains(&ratio), "{n} points: noise {ratio}");
        for (c, s, h) in PEAKS {
            let hit = at(&d.peaks, &t, c);
            assert_eq!(hit.len(), 1, "{n} points, the peak at {c} min in one piece");
            let ratio = hit[0].area * 60.0 / (h * s * std::f64::consts::TAU.sqrt());
            assert!(
                (0.95..1.05).contains(&ratio),
                "{n} points, {c} min: {ratio}"
            );
            let apex = (t[hit[0].apex_i] - c).abs() * 60.0;
            assert!(apex < s / 2.0, "{n} points, {c} min: apex {apex} s away");
            assert!(
                (hit[0].height / h - 1.0).abs() < 0.05,
                "{n} points, {c} min"
            );
        }
    }
}

#[test]
fn a_long_run_of_peaks_of_a_few_points_loses_none() {
    // 60,000 points, one every 0.6 s: a wide hump taller than 40 peaks of 3 points of sigma
    let mut peaks: Vec<(f64, f64, f64)> = (1..=40).map(|k| (k as f64 * 14.0, 1.8, 60.0)).collect();
    peaks.push((300.0, 600.0, 90.0));
    let (t, y) = trace(60_000, 600.0, &peaks, 0.15);
    let d = detect_full(&t, &y, Params::default());
    for (c, ..) in &peaks[..40] {
        let hit = at(&d.peaks, &t, *c);
        assert!(
            hit.iter().any(|p| (t[p.apex_i] - c).abs() * 60.0 < 1.0),
            "the peak at {c} min"
        );
    }
}

#[test]
fn one_sharp_step_does_not_leave_the_other_peaks_in_pieces() {
    // 30,000 points of a 25 minute run: 23 peaks of 5 s and, at the injection, one of 0.2 s
    let mut peaks: Vec<(f64, f64, f64)> = (1..=23).map(|k| (k as f64 + 0.5, 5.0, 100.0)).collect();
    peaks.push((0.4, 0.2, 90.0));
    let (t, y) = trace(30_000, 25.0, &peaks, 0.15);
    let d = detect_full(&t, &y, Params::default());
    for (c, s, h) in peaks {
        let hit = at(&d.peaks, &t, c);
        assert_eq!(hit.len(), 1, "the peak at {c} min in one piece");
        let ratio = hit[0].area * 60.0 / (h * s * std::f64::consts::TAU.sqrt());
        assert!((0.9..1.1).contains(&ratio), "{c} min: {ratio}");
    }
}

#[test]
fn a_noisy_peak_keeps_its_area_at_every_density() {
    // 20 minutes, 9 equal peaks, S/N 30: at 6,000 points the ripple used to stop the borders on the flank
    for (n, sigma) in [1_200, 2_400, 3_600, 6_000, 7_400, 12_000]
        .into_iter()
        .flat_map(|n| [(n, 3.6), (n, 8.0)])
    {
        let peaks: Vec<(f64, f64, f64)> = (1..=9).map(|k| (k as f64 * 2.0, sigma, 100.0)).collect();
        // a uniform noise of +-r has a standard deviation of r / sqrt(3)
        let (t, y) = trace(n, 20.0, &peaks, 100.0 / 30.0 * 3f64.sqrt());
        let d = detect_full(&t, &y, Params::default());
        let areas: Vec<f64> = peaks
            .iter()
            .map(|&(c, s, h)| {
                let hit = at(&d.peaks, &t, c);
                assert_eq!(
                    hit.len(),
                    1,
                    "{n} points, sigma {sigma}: {c} min in one piece"
                );
                hit[0].area * 60.0 / (h * s * std::f64::consts::TAU.sqrt())
            })
            .collect();
        let mean = areas.iter().sum::<f64>() / areas.len() as f64;
        assert!(
            (0.95..1.05).contains(&mean),
            "{n} points, sigma {sigma}: mean {mean}"
        );
        for a in areas {
            assert!((0.85..1.15).contains(&a), "{n} points, sigma {sigma}: {a}");
        }
    }
}

#[test]
fn a_run_full_of_peaks_is_not_left_empty() {
    // 6,000 points, a peak of 12 points of sigma every 120: the means of 4 points leave no flat part to read the noise on
    let peaks: Vec<(f64, f64, f64)> = (0..50)
        .map(|k| {
            (
                k as f64 + 0.5,
                6.0,
                1_000.0 + 100.0 * (k as f64 * 7.3).sin(),
            )
        })
        .collect();
    let (t, y) = trace(6_000, 50.0, &peaks, 5.0);
    let d = detect_full(&t, &y, Params::default());
    let found = peaks
        .iter()
        .filter(|(c, ..)| !at(&d.peaks, &t, *c).is_empty())
        .count();
    assert!(found > 30, "{found} of 50 peaks");
}
