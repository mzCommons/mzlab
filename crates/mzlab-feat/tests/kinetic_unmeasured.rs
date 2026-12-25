//! A file that ends before a peak says nothing of it: its time is not a point of the course (NaN), and never an area of zero. Invented areas.

use mzlab_feat::kinetic::{
    kinetic_report, parent_kinetics, ChainBank, Controls, Coupling, Form, FormBank, Report, Setup,
    Sign, K_PARENT_MIN,
};

const TIMES: [f64; 8] = [0.0, 5.0, 10.0, 20.0, 40.0, 60.0, 90.0, 120.0];
const RATE: f64 = 0.05;

fn decay() -> Vec<f64> {
    TIMES.iter().map(|t| 1e8 * (-RATE * t).exp()).collect()
}

fn forming() -> Vec<f64> {
    TIMES
        .iter()
        .map(|t| 1e7 * (1.0 - (-RATE * t).exp()))
        .collect()
}

/// `y` where the files at `gone` did not reach the peak.
fn without(mut y: Vec<f64>, gone: &[usize]) -> Vec<f64> {
    gone.iter().for_each(|&k| y[k] = f64::NAN);
    y
}

fn report(parent: &[f64], y: &[f64], ctrl: &[f64]) -> Report {
    let (forms, chain) = (FormBank::new(&TIMES), ChainBank::new(&TIMES, K_PARENT_MIN));
    let s = Setup {
        times: &TIMES,
        forms: &forms,
        chain: &chain,
        parent: parent_kinetics(&forms, &TIMES, parent, None),
        pseudo: 1e4,
    };
    kinetic_report(&s, y, ctrl)
}

fn n_points(r: &Report) -> f64 {
    r.evidence
        .params
        .iter()
        .find(|p| p.0 == "n_points")
        .unwrap()
        .1
}

#[test]
fn a_product_keeps_its_shape_when_the_last_files_end_early() {
    let whole = report(&decay(), &forming(), &[0.0]);
    assert_eq!(
        (whole.shape, whole.evidence.sign),
        (Some(Form::Formation), Sign::For)
    );
    for gone in [&[7usize][..], &[6, 7], &[3]] {
        let r = report(&decay(), &without(forming(), gone), &[0.0]);
        assert_eq!(r.shape, Some(Form::Formation), "{gone:?}");
        assert_eq!(r.coupling, Coupling::Coherent, "{gone:?}");
        assert_eq!(r.evidence.sign, Sign::For, "{gone:?}");
        assert_eq!(n_points(&r), (TIMES.len() - gone.len()) as f64);
        assert!(
            (r.k_form / whole.k_form - 1.0).abs() < 0.1,
            "{gone:?} {}",
            r.k_form
        );
    }
}

#[test]
fn an_area_of_zero_is_still_a_point() {
    // the files reach the peak and it is gone: the product was consumed
    let mut y = forming();
    y[6] = 0.0;
    y[7] = 0.0;
    let r = report(&decay(), &y, &[0.0]);
    assert_ne!(r.shape, Some(Form::Formation));
    assert_eq!(n_points(&r), 8.0);
}

#[test]
fn the_parent_keeps_its_rate_when_a_file_ends_early() {
    let forms = FormBank::new(&TIMES);
    let k = |y: &[f64]| parent_kinetics(&forms, &TIMES, y, None).k;
    let whole = k(&decay()).unwrap();
    for gone in [&[1usize][..], &[2, 3], &[7]] {
        let r = k(&without(decay(), gone)).unwrap_or(f64::NAN);
        assert!((r / whole - 1.0).abs() < 0.1, "{gone:?}: {r} for {whole}");
    }
}

#[test]
fn the_plateau_of_the_parent_is_found_across_a_missing_file() {
    // flat while the ion saturates the source, then a collapse
    let y = [1e8, 1e8, 1e8, 1e8, 1e8, 1e6, 1e4, 1e2];
    let forms = FormBank::new(&TIMES);
    assert!(parent_kinetics(&forms, &TIMES, &y, None).saturated);
    assert!(parent_kinetics(&forms, &TIMES, &without(y.to_vec(), &[2]), None).saturated);
}

#[test]
fn controls_that_were_not_measured_prove_nothing() {
    let r = report(&decay(), &without(forming(), &[0]), &[f64::NAN]);
    assert_eq!(r.controls, Controls::NoSignal);
    assert_eq!(r.evidence.sign, Sign::Info);
    // one control that was measured is enough
    let r = report(&decay(), &without(forming(), &[0]), &[f64::NAN, 9e6]);
    assert_eq!(r.controls, Controls::Present);
}
