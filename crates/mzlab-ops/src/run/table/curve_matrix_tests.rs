//! Matrix effect on invented series: lines with a known slope, and a noisy one whose uncertainty the test works out by another formula.

use super::super::tests::{line, note_of, run};
use mzlab_core::json::Value;

const X: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// A solvent series `s*` and a plasma series `p*` of one analyte, with the given areas per unit of concentration.
fn series(solvent: &[f64], plasma: &[f64]) -> (String, String) {
    let mut resp = String::from("sample,name,area,peak\n");
    let mut stds = String::from("sample,concentration,unit,role,matrix\n");
    for (prefix, slopes, matrix) in [("s", solvent, "Solvent"), ("p", plasma, "plasma")] {
        for (x, k) in X.iter().zip(slopes) {
            resp += &format!("{prefix}{x},A,{},ok\n", k * x);
            stds += &format!("{prefix}{x},{x},ng/mL,standard,{matrix}\n");
        }
    }
    (resp, stds)
}

fn effect(doc: &Value) -> Option<&Value> {
    doc.get("curves").unwrap().arr()[0].get("matrix_effect")
}

fn number(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64)
}

fn noted(doc: &Value, reason: &str) -> Vec<String> {
    let text = |l: &Value, k: &str| l.get(k).and_then(Value::str).unwrap_or("").to_string();
    (doc.get("log").unwrap().arr().iter())
        .filter(|l| text(l, "reason") == reason)
        .map(|l| text(l, "note"))
        .collect()
}

/// Standard error of the slope from the normal equations of a 1/x weighted line.
fn slope_error(y: &[f64]) -> (f64, f64) {
    let w: Vec<f64> = X.iter().map(|x| 1.0 / x).collect();
    let sum = |f: &dyn Fn(usize) -> f64| (0..X.len()).map(f).sum::<f64>();
    let (sw, sx, sy) = (sum(&|i| w[i]), sum(&|i| w[i] * X[i]), sum(&|i| w[i] * y[i]));
    let (sxx, sxy) = (sum(&|i| w[i] * X[i] * X[i]), sum(&|i| w[i] * X[i] * y[i]));
    let det = sw * sxx - sx * sx;
    let (b, a) = ((sw * sxy - sx * sy) / det, (sxx * sy - sx * sxy) / det);
    let ssr = sum(&|i| w[i] * (y[i] - a - b * X[i]).powi(2));
    (b, (ssr / 4.0 * sw / det).sqrt())
}

#[test]
fn the_slopes_of_the_two_series_give_the_effect() {
    let (r, s) = series(&[100.0; 6], &[80.0; 6]);
    let (doc, csv, _) = run(&[], &r, &s);
    let m = &effect(&doc).unwrap().arr()[0];
    assert_eq!(m.get("matrix").and_then(Value::str), Some("plasma"));
    assert!((number(m, "pct").unwrap() + 20.0).abs() < 1e-9);
    assert!(number(m, "u_pct").unwrap() < 1e-9);
    // the line of the curve is the solvent one; a matrix standard is read on it and says so
    let curve = &doc.get("curves").unwrap().arr()[0];
    assert!((number(curve, "b").unwrap() - 100.0).abs() < 1e-9);
    assert_eq!(number(curve, "n"), Some(6.0));
    assert_eq!(note_of(line(&csv, "A,p8,")), "matrix_standard");
    assert_eq!(note_of(line(&csv, "A,s8,")), "ok");
    assert_eq!(noted(&doc, "matrix_line"), ["plasma"]);
}

#[test]
fn the_uncertainty_is_propagated_from_the_two_slopes() {
    let solvent = [101.0, 97.0, 104.0, 99.0, 100.5, 98.5];
    let plasma = [72.0, 68.0, 71.0, 69.5, 70.5, 70.0];
    let (r, s) = series(&solvent, &plasma);
    let (doc, ..) = run(&[], &r, &s);
    let m = &effect(&doc).unwrap().arr()[0];
    let y = |k: [f64; 6]| -> Vec<f64> { X.iter().zip(k).map(|(x, k)| x * k).collect() };
    let ((bs, us), (bm, um)) = (slope_error(&y(solvent)), slope_error(&y(plasma)));
    let pct = 100.0 * (bm / bs - 1.0);
    let u = 100.0 * bm / bs * ((us / bs).powi(2) + (um / bm).powi(2)).sqrt();
    assert!((number(m, "pct").unwrap() - pct).abs() < 1e-7);
    assert!((number(m, "u_pct").unwrap() - u).abs() < 1e-7);
    assert!((number(m, "s_b").unwrap() - um).abs() < 1e-7);
    assert!((number(m, "solvent_s_b").unwrap() - us).abs() < 1e-7);
}

#[test]
fn levels_with_no_peak_under_the_range_do_not_count() {
    let (mut r, mut s) = series(&[100.0; 6], &[80.0; 6]);
    for (prefix, matrix) in [("s", ""), ("p", "plasma")] {
        for x in [0.1, 0.2, 0.5] {
            r += &format!("{prefix}{x},A,,no_peak\n");
            s += &format!("{prefix}{x},{x},ng/mL,standard,{matrix}\n");
        }
    }
    let (doc, ..) = run(&[], &r, &s);
    let m = &effect(&doc).unwrap().arr()[0];
    assert!((number(m, "pct").unwrap() + 20.0).abs() < 1e-9);
    assert_eq!(number(m.get("standards").unwrap(), "n"), Some(6.0));
}

#[test]
fn a_line_that_does_not_pass_gives_no_number() {
    // plasma: half the levels far from any straight line
    let (r, s) = series(&[100.0; 6], &[80.0, 20.0, 160.0, 30.0, 150.0, 80.0]);
    let (doc, ..) = run(&[], &r, &s);
    let m = &effect(&doc).unwrap().arr()[0];
    assert_eq!((number(m, "pct"), number(m, "u_pct")), (None, None));
    assert_eq!(noted(&doc, "no_matrix_effect"), ["plasma: matrix_line"]);
    // five levels in solvent are too few, whatever their fit
    let (r, s) = series(&[100.0; 5], &[80.0; 6]);
    let (doc, ..) = run(&[], &r, &s);
    assert_eq!(number(&effect(&doc).unwrap().arr()[0], "pct"), None);
    assert_eq!(noted(&doc, "no_matrix_effect"), ["plasma: solvent_line"]);
    // and a quadratic has no single slope
    let (r, s) = series(&[100.0; 6], &[80.0; 6]);
    let quadratic = [("model", "quadratic")];
    let (doc, ..) = run(&quadratic, &r, &s);
    assert_eq!(number(&effect(&doc).unwrap().arr()[0], "pct"), None);
    assert_eq!(
        noted(&doc, "no_matrix_effect"),
        ["plasma: model_not_linear"]
    );
}

#[test]
fn without_a_solvent_series_nothing_changes() {
    let (r, s) = series(&[], &[80.0; 6]);
    let (doc, csv, _) = run(&[], &r, &s);
    assert!(effect(&doc).is_none());
    assert_eq!(number(&doc.get("curves").unwrap().arr()[0], "n"), Some(6.0));
    assert_eq!(note_of(line(&csv, "A,p8,")), "ok");
}
