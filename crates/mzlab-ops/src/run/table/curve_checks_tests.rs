//! The checks of a line and the lines by batch on invented responses whose answers are worked out by hand.

use super::super::tests::{line, run};
use super::*;
use mzlab_core::error::Error;

fn at<'a>(v: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => &v.arr()[i],
        _ => v.get(k).unwrap_or_else(|| panic!("no {k}")),
    })
}

fn n(v: &Value, path: &[&str]) -> f64 {
    at(v, path).f64().unwrap_or(f64::NAN)
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{got} != {want}");
}

/// Two batches with the same standards; the instrument answers twice as much in the second. QC at 5, a sample at 4.
fn two_batches() -> (String, String) {
    let mut resp = String::from("sample,name,area\n");
    let mut stds = String::from("sample,concentration,unit,role,batch\n");
    for (b, k) in [("one", 100.0), ("two", 200.0)] {
        for x in [1.0, 2.0, 4.0, 8.0] {
            resp += &format!("{b}-{x},A,{}\n", k * x);
            stds += &format!("{b}-{x},{x},ng/mL,standard,{b}\n");
        }
        for (i, x) in [4.9, 5.1].iter().enumerate() {
            resp += &format!("{b}-q{i},A,{}\n", k * x);
            stds += &format!("{b}-q{i},5,ng/mL,qc,{b}\n");
        }
        resp += &format!("{b}-u,A,{}\n", k * 4.0);
        stds += &format!("{b}-u,,,sample,{b}\n");
    }
    (resp, stds)
}

fn amount(csv: &str, start: &str) -> f64 {
    let cell = line(csv, start).split(',').nth(7).unwrap();
    cell.parse().unwrap()
}

#[test]
fn each_batch_has_the_line_of_its_own_standards() {
    let (r, s) = two_batches();
    let (doc, csv, warn) = run(&[("batches", "separate")], &r, &s);
    assert_eq!(at(&doc, &["curves"]).arr().len(), 2);
    near(n(&doc, &["curves", "0", "b"]), 100.0);
    near(n(&doc, &["curves", "1", "b"]), 200.0);
    assert_eq!(at(&doc, &["curves", "1", "batch"]).str(), Some("two"));
    near(amount(&csv, "A,one-u,"), 4.0);
    near(amount(&csv, "A,two-u,"), 4.0);
    assert!(csv.lines().next().unwrap().ends_with(",batch"));
    assert!(line(&csv, "A,two-u,").ends_with(",two"));
    assert_eq!(warn, ["warn.flow.curve.limits"]); // an exact line: its ICH limits are about zero
                                                  // 4.9 and 5.1 in both batches: no difference between them, sd 0.1414 inside
    near(n(&doc, &["qc_batches", "0", "mean"]), 5.0);
    near(n(&doc, &["qc_batches", "0", "bias_pct"]), 0.0);
    near(
        n(&doc, &["qc_batches", "0", "cv_within_pct"]),
        2.0 * 2f64.sqrt(),
    );
}

#[test]
fn one_line_over_two_batches_is_kept_and_said() {
    let (r, s) = two_batches();
    let (doc, csv, warn) = run(&[], &r, &s);
    assert_eq!(at(&doc, &["curves"]).arr().len(), 1);
    assert_eq!(warn, ["warn.flow.curve.batches"]);
    let log = at(&doc, &["log"]).arr();
    let hit = log
        .iter()
        .find(|l| at(l, &["reason"]).str() == Some("batches_together"));
    assert_eq!(at(hit.unwrap(), &["note"]).str(), Some("one, two"));
    // the line runs between the two: neither sample is right, and no QC is within 15 %
    assert!(amount(&csv, "A,one-u,") < 3.0 && amount(&csv, "A,two-u,") > 5.0);
    assert_eq!(n(&doc, &["curves", "0", "checks", "qc", "0", "n"]), 4.0);
    assert_eq!(
        n(&doc, &["curves", "0", "checks", "qc", "0", "within"]),
        0.0
    );
    assert!(!csv.lines().next().unwrap().contains("batch"));
}

#[test]
fn a_batch_without_standards_gets_no_number_from_another() {
    let (r, s) = two_batches();
    let s: String = (s.lines())
        .filter(|l| !(l.starts_with("two-") && l.contains(",standard,")))
        .map(|l| format!("{l}\n"))
        .collect();
    let r: String = (r.lines())
        .filter(|l| {
            !["two-1,", "two-2,", "two-4,", "two-8,"]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let (doc, csv, warn) = run(&[("batches", "separate")], &r, &s);
    assert_eq!(
        at(&doc, &["curves", "1", "error"]).str(),
        Some("err.flow.curve.points")
    );
    assert!(line(&csv, "A,two-u,").contains(",no_curve,"));
    near(amount(&csv, "A,one-u,"), 4.0);
    assert_eq!(warn, ["warn.flow.curve.failed", "warn.flow.curve.limits"]);
    let qc = ["curves", "1", "checks", "qc", "0"];
    assert_eq!(n(at(&doc, &qc), &["n"]), 2.0);
    assert_eq!(n(at(&doc, &qc), &["measured"]), 0.0);
}

#[test]
fn a_sample_of_no_batch_is_logged() {
    let (mut r, s) = two_batches();
    r += "stray,A,400\n";
    let (doc, csv, _) = run(&[("batches", "separate")], &r, &s);
    assert!(line(&csv, "A,stray,").contains(",no_curve,"));
    let log = at(&doc, &["log"]).arr();
    assert!(log
        .iter()
        .any(|l| at(l, &["reason"]).str() == Some("no_batch")
            && at(l, &["sample"]).str() == Some("stray")));
}

#[test]
fn batches_takes_two_words() {
    let (r, s) = two_batches();
    let p = [("batches".to_string(), Value::Str("each".into()))];
    let e: Error = curve_text(&p, r.as_bytes(), s.as_bytes()).unwrap_err();
    assert_eq!(e.key, "err.flow.curve.param");
}

/// Standards 1..20 with an internal standard of 1000, the top one flattened by the detector, a QC near the lowest standard, a blank with some analyte.
#[test]
fn the_checks_count_what_is_near_its_nominal_value() {
    let mut r = String::from("sample,name,area\n");
    let mut s = String::from("sample,concentration,role\n");
    for (x, y) in [
        (1.0, 100.0),
        (2.0, 200.0),
        (5.0, 500.0),
        (10.0, 1000.0),
        (100.0, 6000.0),
    ] {
        r += &format!("s{x},A,{y}\ns{x},IS,1000\n");
        s += &format!("s{x},{x},standard\n");
    }
    // QC of 1 (the lowest standard: 20 %) at 1.18 and 1.22; QC of 5 (15 %) at 5.7 and 5.8; one QC of 5 without its internal standard
    for (q, x, y, is) in [
        ("q1", 1, 118.0, "800"),
        ("q2", 1, 122.0, "1000"),
        ("q3", 5, 570.0, "1000"),
        ("q4", 5, 580.0, "1000"),
        ("q5", 5, 500.0, ""),
    ] {
        let y = if q == "q1" { y * 0.8 } else { y };
        r += &format!("{q},A,{y}\n{q},IS,{is}\n");
        s += &format!("{q},{x},qc\n");
    }
    r += "b,A,30\nb,IS,50\nu,A,400\nu,IS,2000\n";
    s += "b,,blank\nu,,sample\n";
    let par = [
        ("istd", "IS"),
        ("zero", "true"),
        ("exclude", "A|s100|the detector is saturated"),
    ];
    let (doc, ..) = run(&par, &r, &s);
    let c = at(&doc, &["curves", "0", "checks"]);
    assert_eq!(
        (n(c, &["standards", "n"]), n(c, &["standards", "within"])),
        (5.0, 4.0)
    );
    let qc = |i: &str, k: &str| n(c, &["qc", i, k]);
    assert_eq!(
        (qc("0", "n"), qc("0", "within"), qc("0", "tol_pct")),
        (2.0, 1.0, 20.0)
    );
    near(qc("0", "bias_pct"), 20.0);
    assert_eq!((qc("1", "n"), qc("1", "measured")), (3.0, 2.0));
    assert_eq!((qc("1", "within"), qc("1", "tol_pct")), (1.0, 15.0));
    near(n(c, &["blanks", "0", "lloq_pct"]), 30.0);
    near(n(c, &["blanks", "0", "istd_pct"]), 5.0);
    assert_eq!(
        (n(c, &["istd", "n"]), n(c, &["istd", "missing"])),
        (11.0, 1.0)
    );
    near(n(c, &["istd", "lowest", "pct"]), 80.0);
    assert_eq!(at(c, &["istd", "highest", "sample"]).str(), Some("u"));
    // with the flattened standard in the line it no longer comes back near its nominal value
    let (doc, ..) = run(&par[..2], &r, &s);
    let within = n(&doc, &["curves", "0", "checks", "standards", "within"]);
    assert!(within < 4.0, "{within}");
}

#[test]
fn precision_follows_the_analysis_of_variance() {
    // means 10 and 14, each ±1: inside 2; MSB = 16, MSW = 2, n = 2, total = 2 + 7 = 9
    let (i, t) = precision(&[vec![9.0, 11.0], vec![13.0, 15.0]]);
    near(i.unwrap(), 100.0 * 2f64.sqrt() / 12.0);
    near(t.unwrap(), 100.0 * 3.0 / 12.0);
    // unequal batches: 10, 10, 10 and 16: MSW = 0, MSB = 27, n0 = 4 - 10/4 = 1.5, total = 18
    let (i, t) = precision(&[vec![10.0, 10.0, 10.0], vec![16.0]]);
    near(i.unwrap(), 0.0);
    near(t.unwrap(), 100.0 * 18f64.sqrt() / 11.5);
    // one value for each batch
    let (i, t) = precision(&[vec![9.0], vec![11.0]]);
    assert_eq!(i, None);
    near(t.unwrap(), 10.0 * 2f64.sqrt());
}
