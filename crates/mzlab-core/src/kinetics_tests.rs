//! `fit_decay` and `fit_consecutive` against the grid search as it was before it kept its buffers (one `Vec` per profile and per sum,
//! the first grid rebuilt for every resample): the same bits for the scale, the constant, the sse and the bootstrap interval.

use super::*;

fn old_best(
    ks: &[f64],
    yy: &[f64],
    shape: &dyn Fn(f64) -> Vec<f64>,
    clamp0: bool,
) -> (f64, f64, f64) {
    let rows: Vec<(f64, f64)> = ks
        .iter()
        .map(|&k| {
            let e = shape(k);
            let ee = psum(&e.iter().map(|v| v * v).collect::<Vec<_>>());
            let mut a =
                psum(&e.iter().zip(yy).map(|(a, b)| a * b).collect::<Vec<_>>()) / ee.max(1e-300);
            if clamp0 {
                a = a.max(0.0);
            }
            (a, sum_sq(yy.iter().zip(&e).map(|(y, v)| y - a * v)))
        })
        .collect();
    let i = argmin(&rows.iter().map(|r| r.1).collect::<Vec<_>>());
    (rows[i].0, ks[i], rows[i].1)
}

fn old_decay(t: &[f64], yy: &[f64]) -> (f64, f64, f64) {
    let mut ks = vec![0.0];
    ks.extend(rate_grid(t, 160));
    let shape = |k: f64| t.iter().map(|x| libm::exp(-k * x)).collect::<Vec<f64>>();
    for _ in 0..2 {
        let rows: Vec<f64> = ks
            .iter()
            .map(|&k| old_best(&[k], yy, &shape, false).2)
            .collect();
        let i = argmin(&rows);
        ks = linspace(ks[i.saturating_sub(1)], ks[(i + 1).min(ks.len() - 1)], 60);
        ks.retain(|&k| k >= 0.0);
        if ks.is_empty() {
            ks = vec![0.0];
        }
    }
    old_best(&ks, yy, &shape, false)
}

fn old_shape(t: &[f64], k1: f64, k2: f64) -> Vec<f64> {
    let d = k2 - k1;
    if d.abs() < 1e-6 * k1.max(1e-9) {
        return t.iter().map(|x| k1 * x * libm::exp(-k1 * x)).collect();
    }
    t.iter()
        .map(|x| k1 / d * (libm::exp(-k1 * x) - libm::exp(-k2 * x)))
        .collect()
}

fn old_boot(
    y: &[f64],
    fit: &[f64],
    n_boot: usize,
    seed: u32,
    solve: &dyn Fn(&[f64]) -> f64,
) -> [f64; 2] {
    let res: Vec<f64> = y.iter().zip(fit).map(|(a, b)| a - b).collect();
    let mut rng = Pcg64::new(seed);
    let ks: Vec<f64> = (0..n_boot)
        .map(|_| {
            let yb: Vec<f64> = rng
                .choice_replace(res.len(), res.len())
                .iter()
                .zip(fit)
                .map(|(&i, f)| f + res[i])
                .collect();
            solve(&yb)
        })
        .collect();
    [percentile(&ks, 2.5), percentile(&ks, 97.5)]
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn ci(v: &Value, k: &str) -> Vec<f64> {
    match v.get(k) {
        Some(Value::Arr(a)) => a.iter().map(|x| x.f64().unwrap_or(f64::NAN)).collect(),
        _ => Vec::new(),
    }
}

/// Series of 1 to 20 points: falls, rises, a hump, flat and all-zero ones, repeated and unsorted times.
fn series() -> Vec<(Vec<f64>, Vec<f64>)> {
    let mut rng = Pcg64::new(7);
    let mut out = Vec::new();
    for (n, k, noise) in [
        (1, 0.1, 0.0),
        (2, 0.1, 0.0),
        (3, 0.05, 0.02),
        (6, 0.2, 0.05),
        (8, 0.0, 0.1),
        (20, 0.5, 0.01),
    ] {
        let jitter: Vec<f64> = rng
            .integers(1000, 2 * n)
            .iter()
            .map(|&v| v as f64 / 1000.0 - 0.5)
            .collect();
        let t: Vec<f64> = (0..n)
            .map(|i| [0.0, 5.0, 5.0, 15.0, 30.0, 10.0, 60.0, 45.0][i % 8] + (i / 8) as f64 * 7.0)
            .collect();
        let fall: Vec<f64> = t
            .iter()
            .zip(&jitter)
            .map(|(x, j)| libm::exp(-k * x) * (1.0 + noise * j))
            .collect();
        let hump: Vec<f64> = t
            .iter()
            .zip(&jitter[n..])
            .map(|(x, j)| x * libm::exp(-0.08 * x) * (1.0 + noise * j))
            .collect();
        let rise: Vec<f64> = fall.iter().map(|v| 1.0 - v).collect();
        out.extend([
            (t.clone(), fall),
            (t.clone(), hump),
            (t.clone(), rise),
            (t.clone(), vec![0.0; n]),
            (t, vec![3.5; n]),
        ]);
    }
    out
}

#[test]
fn the_fits_keep_their_bits() {
    for (t, y) in series() {
        let (a, k, sse) = old_decay(&t, &y);
        let fit: Vec<f64> = t.iter().map(|x| a * libm::exp(-k * x)).collect();
        let want = old_boot(&y, &fit, 20, 3, &|yb| old_decay(&t, yb).1);
        let got = fit_decay(&t, &y, 20, 3);
        let what = format!("decay, t {t:?} y {y:?}");
        assert_eq!(
            bits(&[get(&got, "A"), get(&got, "k"), get(&got, "sse")]),
            bits(&[a, k, sse]),
            "{what}"
        );
        assert_eq!(bits(&ci(&got, "k_ci")), bits(&want), "{what}");
        for k1 in [0.02, 1.5] {
            let k2s = rate_grid(&t, 500);
            let solve = |yy: &[f64]| old_best(&k2s, yy, &|k2| old_shape(&t, k1, k2), true);
            let (s, k2, sse) = solve(&y);
            let fit: Vec<f64> = old_shape(&t, k1, k2).iter().map(|v| s * v).collect();
            let want = old_boot(&y, &fit, 8, 5, &|yb| solve(yb).1);
            let (o, sse_out) = fit_consecutive(&t, &y, k1, 8, 5);
            let got = o.done();
            let what = format!("formation-decay k1 {k1}, t {t:?} y {y:?}");
            assert_eq!(
                bits(&[get(&got, "s"), get(&got, "k2"), get(&got, "sse"), sse_out]),
                bits(&[s, k2, sse, sse]),
                "{what}"
            );
            assert_eq!(bits(&ci(&got, "k2_ci")), bits(&want), "{what}");
        }
    }
}

fn first_order(t: &[f64], k: f64) -> Vec<f64> {
    let start = t.iter().copied().fold(f64::INFINITY, f64::min);
    t.iter()
        .map(|x| 1e5 * libm::exp(-k * (x - start)))
        .collect()
}

#[test]
fn a_known_rate_is_found_with_a_last_point_far_from_the_others() {
    let t = [0.0, 5.0, 10.0, 15.0, 30.0, 60.0, 1440.0];
    for k in [0.002, 0.03, 0.1, 0.5] {
        let f = fit_decay(&t, &first_order(&t, k), 20, 0);
        assert!(
            (get(&f, "k") / k - 1.0).abs() < 1e-3,
            "k {k}: {}",
            get(&f, "k")
        );
        assert!((get(&f, "half_life") * k / std::f64::consts::LN_2 - 1.0).abs() < 1e-3);
        let c = ci(&f, "k_ci");
        assert!(c[0] <= k * 1.001 && c[1] >= k * 0.999, "k {k}: {c:?}");
    }
    let mut y = Vec::new();
    consecutive_shape(&t, 0.1, 0.2, &mut y);
    let (o, _) = fit_consecutive(&t, &y, 0.1, 8, 0);
    assert!((get(&o.done(), "k2") / 0.2 - 1.0).abs() < 0.02);
}

#[test]
fn a_series_that_starts_late_has_the_rate_of_the_same_series_from_zero() {
    let t = [1440.0, 1445.0, 1450.0, 1460.0, 1500.0];
    let f = fit_decay(&t, &first_order(&t, 0.3), 20, 0);
    assert!((get(&f, "k") / 0.3 - 1.0).abs() < 1e-3, "{}", get(&f, "k"));
}

/// k1 = 0.6 from 1440 min: `A` at time 0 was e^864 (null in JSON) and the product, fitted on underflowed exponentials, had k2 0.028.
#[test]
fn a_late_series_counts_from_its_first_time_and_says_so() {
    let t = [1440.0, 1445.0, 1450.0, 1460.0, 1500.0];
    let f = fit_decay(&t, &first_order(&t, 0.6), 20, 0);
    assert!((get(&f, "A") / 1e5 - 1.0).abs() < 1e-3, "{}", get(&f, "A"));
    assert_eq!(get(&f, "t_zero"), 1440.0);
    let from: Vec<f64> = t.iter().map(|x| x - 1440.0).collect();
    let mut y = Vec::new();
    consecutive_shape(&from, 0.6, 0.2, &mut y);
    let (late, _) = fit_consecutive(&t, &y, 0.6, 8, 0);
    let (zero, _) = fit_consecutive(&from, &y, 0.6, 8, 0);
    let (late, zero) = (late.done(), zero.done());
    assert!((get(&late, "k2") / 0.2 - 1.0).abs() < 0.02);
    for k in ["s", "k2", "sse"] {
        assert_eq!(get(&late, k), get(&zero, k), "{k}");
    }
    assert_eq!(get(&late, "t_max"), 1440.0 + get(&zero, "t_max"));
    assert!(zero.get("t_zero").is_none());
    // a series that starts a little after 0 keeps the clock of its times
    let f = fit_decay(&[10.0, 20.0, 40.0], &[50.0, 25.0, 6.25], 8, 0);
    assert!(f.get("t_zero").is_none() && (get(&f, "A") - 100.0).abs() < 0.5);
}
