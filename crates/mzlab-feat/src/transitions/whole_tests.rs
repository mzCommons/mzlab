//! A jagged peak of `chrom.transitions` is integrated whole (`peak1d::whole`, `whole.rs`), on counting traces with invented values.

use super::*;
use mzlab_core::json::Value;

pub(super) const TABLE: &str = "name;q1;q3;polarity;rt;rt_window\nionA;300;150;+;2.0;0.3\n";
const FREE: &str = "name;q1;q3;polarity;rt;rt_window\nionA;300;150;+;;\n";
/// Standard deviation of the peaks, min.
const SIGMA: f64 = 0.08;

/// A channel of Poisson counts, one point every `cycle` s over 4 min: a background of 0.3 counts and the peaks `at` (RT, height).
pub(super) fn counted(at: &[(f64, f64)], cycle: f64, seed: &mut u64) -> Channel {
    let mut uniform = || {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((*seed >> 33) as f64 + 0.5) / (1u64 << 31) as f64
    };
    let t: Vec<f64> = (0..(240.0 / cycle) as usize)
        .map(|i| i as f64 * cycle / 60.0)
        .collect();
    let y = (t.iter())
        .map(|t| {
            let top = |(c, h): &(f64, f64)| h * (-0.5 * ((t - c) / SIGMA).powi(2)).exp();
            let mean = at.iter().map(top).sum::<f64>() + 0.3;
            let (limit, mut k, mut p) = ((-mean).exp(), 0.0, uniform());
            while p > limit {
                k += 1.0;
                p *= uniform();
            }
            k
        })
        .collect();
    Channel {
        q1: 300.0,
        q3: Some(150.0),
        polarity: Some(1),
        t,
        y,
    }
}

/// height x sigma x sqrt(2 pi), in counts x s.
pub(super) fn truth(h: f64) -> f64 {
    h * SIGMA * 60.0 * (2.0 * std::f64::consts::PI).sqrt()
}

/// The rows of the step's text, as numbers of the columns `cols`.
fn read(out: &str, table: &str, base: &str, c: Channel, cols: &[&str]) -> Vec<Vec<f64>> {
    let p = |k: &str, v: &str| (k.to_string(), Value::Str(v.into()));
    let params = [p("output", out), p("baseline", base)];
    let text = channels_text(&params, table, &[("s".into(), vec![c])]).unwrap();
    let head: Vec<&str> = text.lines().next().unwrap().split(',').collect();
    let at = |c: &&str| head.iter().position(|h| h == c).unwrap();
    (text.lines().skip(1))
        .map(|l| l.split(',').collect::<Vec<_>>())
        .map(|l| cols.iter().map(|c| l[at(c)].parse().unwrap()).collect())
        .collect()
}

#[test]
fn a_jagged_peak_is_integrated_whole_with_both_baselines() {
    let seed = &mut 7;
    for h in [40.0, 100.0, 400.0] {
        for base in ["edges", "zero"] {
            for _ in 0..10 {
                let c = counted(&[(2.0, h)], 0.25, seed);
                let v = &read("peaks", TABLE, base, c, &["area", "fwhm_s"])[0];
                assert!(
                    (v[0] / truth(h) - 1.0).abs() < 0.15,
                    "{base} {h}: area {} against {}",
                    v[0],
                    truth(h)
                );
                // the width of a Gaussian at half height is 2.355 sigma
                let width = 2.355 * SIGMA * 60.0;
                assert!((v[1] / width - 1.0).abs() < 0.35, "{h}: width {}", v[1]);
            }
        }
    }
}

#[test]
fn one_jagged_peak_is_one_candidate_and_two_isomers_are_two() {
    let seed = &mut 3;
    for (at, n) in [
        (&[(2.0, 100.0)][..], 1),
        (&[(1.6, 100.0), (2.4, 60.0)][..], 2),
    ] {
        for _ in 0..10 {
            let c = counted(at, 0.25, seed);
            let mut v = read("candidates", FREE, "edges", c, &["apex_rt", "area_max"]);
            // a few counts in a row on the empty background may pass the S/N: they are not a part of the peak
            v.retain(|v| v[1] > 0.02 * truth(100.0));
            assert_eq!(v.len(), n, "{at:?}: {v:?}");
            for (v, (rt, h)) in v.iter().zip(at) {
                assert!((v[0] - rt).abs() < 0.06, "{v:?}");
                assert!((v[1] / truth(*h) - 1.0).abs() < 0.15, "{v:?}");
            }
        }
    }
}

#[test]
fn the_flank_of_a_neighbour_does_not_take_its_whole_area() {
    // the window of the row, 1.7 to 2.3 min, ends on the flank of a peak at 2.42 min
    let c = counted(&[(2.42, 5000.0)], 0.5, &mut 5);
    let v = &read("peaks", TABLE, "edges", c, &["area"])[0];
    assert!(v[0] < 0.5 * truth(5000.0), "{}", v[0]);
}

#[test]
fn a_valley_between_two_touching_peaks_stays_the_limit() {
    let seed = &mut 9;
    for _ in 0..10 {
        let c = counted(&[(1.9, 900.0), (2.2, 500.0)], 0.25, seed);
        let v = &read("peaks", TABLE, "edges", c, &["area"])[0];
        assert!((v[0] / truth(900.0) - 1.0).abs() < 0.1, "{}", v[0]);
    }
}

#[test]
fn a_weak_peak_does_not_take_the_single_counts_around_it() {
    // a peak of a few points on a background of one count in four points
    let seed = &mut 21;
    let mut ratio = Vec::new();
    for _ in 0..40 {
        let mut c = counted(&[(2.0, 0.0)], 0.5, seed);
        let top = |t: f64| (12.0 * (-0.5 * ((t - 2.0) / 0.015).powi(2)).exp()).round();
        (0..c.t.len()).for_each(|i| c.y[i] += top(c.t[i]));
        let v = &read("peaks", TABLE, "edges", c, &["area"])[0];
        ratio.push(v[0] / (truth(12.0) * 0.015 / SIGMA));
    }
    let mean = ratio.iter().sum::<f64>() / ratio.len() as f64;
    assert!((mean - 1.0).abs() < 0.2, "{mean}");
}
