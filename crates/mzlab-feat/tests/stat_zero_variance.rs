//! `table.stats` on rows that no file detects: every group is constant, so its variance is exactly 0 and the row gets t 0, p 1 (Welch) and no F (ANOVA),
//! never a statistic made of rounding errors of the mean (S1 of the audit).

#[path = "shared/layout.rs"]
mod layout;

use layout::layout;
use mzlab_feat::stat::{compare, StatsOpts};

/// Row 0 is absent in every file; row 1 has a real spread so the pseudocount of the data is defined.
fn matrix(files: usize) -> Vec<Vec<f64>> {
    matrix_scaled(files, 5000.0)
}

fn matrix_scaled(files: usize, base: f64) -> Vec<Vec<f64>> {
    let spread = (0..files).map(|i| base + base * 0.14 * i as f64).collect();
    vec![vec![0.0; files], spread]
}

fn given(p: f64) -> StatsOpts {
    StatsOpts {
        pseudo: Some(p),
        ..StatsOpts::default()
    }
}

#[test]
fn an_all_absent_row_gets_t_0_and_p_1_under_default_options() {
    // the pseudocount comes from the data (3 x the median of the reference): sweep the scale of the other row so that it takes many values
    for sizes in [[5, 10], [6, 12], [10, 10]] {
        for k in 0..200 {
            let base = 400.0 + 25.0 * k as f64;
            let (lay, m) = (layout(&sizes), matrix_scaled(sizes[0] + sizes[1], base));
            let out = compare(&m, &lay, &[(0, 1)], &StatsOpts::default()).unwrap();
            let r = &out.comparisons[0].rows[0];
            assert_eq!((r.t, r.p), (0.0, 1.0), "{sizes:?} base {base}: {r:?}");
            let a = &out.anova.rows[0];
            assert!(a.f.is_nan() && a.p.is_nan(), "{sizes:?} base {base}: {a:?}");
        }
    }
}

#[test]
fn no_pseudocount_and_no_group_size_turns_a_constant_row_into_a_hit() {
    // sizes 2.. : below MIN_REPLICATES the comparison is refused and has no rows
    for n in 2..=20usize {
        for pseudo in 1000..2000 {
            let (lay, m) = (layout(&[n, 2 * n]), matrix(3 * n));
            let out = compare(&m, &lay, &[(0, 1)], &given(pseudo as f64)).unwrap();
            if n < 3 {
                assert!(out.comparisons[0].refused.is_some() && out.anova.rows.is_empty());
                continue;
            }
            let r = &out.comparisons[0].rows[0];
            assert!(
                r.t == 0.0 && r.p == 1.0,
                "welch n {n} pseudo {pseudo}: {r:?}"
            );
            let a = &out.anova.rows[0];
            assert!(
                a.f.is_nan() && a.p.is_nan(),
                "anova n {n} pseudo {pseudo}: {a:?}"
            );
        }
    }
    // three groups, as in the audit (3 + 3 + 3, pseudocount 3000)
    let out = compare(&matrix(9), &layout(&[3, 3, 3]), &[(0, 1)], &given(3000.0)).unwrap();
    assert!(out.anova.rows[0].f.is_nan() && out.anova.rows[0].p.is_nan());
}

#[test]
fn a_relative_spread_of_1e_9_keeps_its_variance() {
    let lay = layout(&[3, 3]);
    let base = 100_000.0_f64;
    let m = vec![
        vec![base, base * (1.0 + 1e-9), base, base, base, base],
        vec![5000.0, 5100.0, 5200.0, 5300.0, 5400.0, 5500.0],
    ];
    let out = compare(&m, &lay, &[(0, 1)], &given(1000.0)).unwrap();
    let r = &out.comparisons[0].rows[0];
    assert!(r.t != 0.0 && r.t.is_finite() && r.p < 1.0, "{r:?}");
    assert!(out.anova.rows[0].f.is_finite() && out.anova.rows[0].f > 0.0);
}

#[test]
fn a_row_constant_in_one_group_and_varying_in_the_other_keeps_its_numbers() {
    // group a constant (absent), group b varies: the numbers were taken from the code before the change.
    let lay = layout(&[4, 6]);
    let mut m = matrix(10);
    for (i, v) in [0.0, 1500.0, 0.0, 9000.0, 2500.0, 40000.0]
        .iter()
        .enumerate()
    {
        m[0][4 + i] = *v;
    }
    let out = compare(&m, &lay, &[(0, 1)], &given(1000.0)).unwrap();
    let r = &out.comparisons[0].rows[0];
    assert_eq!(
        (r.t, r.df, r.p),
        (2.324229279693834, 5.0, 0.0676959685117248)
    );
    let a = &out.anova.rows[0];
    assert_eq!((a.f, a.p), (3.4573067165351152, 0.10002528427758543));
}
