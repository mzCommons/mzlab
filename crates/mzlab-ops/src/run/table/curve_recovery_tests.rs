//! Recovery on invented responses of an exact line (area = 100 × concentration), worked out by hand.

use super::super::tests::{line, note_of, run};
use mzlab_core::json::Value;

fn at<'a>(v: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => &v.arr()[i],
        _ => v.get(k).unwrap_or_else(|| panic!("no {k}")),
    })
}

fn near(v: &Value, path: &[&str], want: f64) {
    let got = at(v, path).f64().unwrap_or(f64::NAN);
    assert!((got - want).abs() < 1e-6, "{path:?}: {got} != {want}");
}

fn curve() -> (String, String) {
    let mut resp = String::from("sample,name,area,peak\n");
    let mut stds = String::from("sample,concentration,unit,role,unspiked\n");
    for x in [1.0, 2.0, 4.0, 8.0] {
        resp += &format!("s{x},A,{},ok\n", 100.0 * x);
        stds += &format!("s{x},{x},ng/mL,standard,\n");
    }
    (resp, stds)
}

fn reasons(doc: &Value) -> Vec<(String, String)> {
    let text = |l: &Value, k: &str| at(l, &[k]).str().unwrap_or("").to_string();
    at(doc, &["log"])
        .arr()
        .iter()
        .map(|l| (text(l, "reason"), text(l, "note")))
        .collect()
}

#[test]
fn recovery_is_the_gain_over_the_unspiked_matrix_by_added_level() {
    let (mut r, mut s) = curve();
    // the matrix holds 1 and 1.2 (mean 1.1); added 2: found 3.1 and 2.9 = 100 % and 90 %; added 4: found 4.3 = 80 %
    for (name, x, role) in [("u1", 1.0, "sample"), ("u2", 1.2, "sample")] {
        r += &format!("{name},A,{},ok\n", 100.0 * x);
        s += &format!("{name},,,{role},\n");
    }
    for (name, x, added) in [("k1", 3.1, 2.0), ("k2", 2.9, 2.0), ("k3", 4.3, 4.0)] {
        r += &format!("{name},A,{},ok\n", 100.0 * x);
        s += &format!("{name},{added},ng/mL,spike,u1|u2\n");
    }
    let (doc, csv, warn) = run(&[], &r, &s);
    let rec = ["curves", "0", "checks", "recovery"];
    let at_level = |k: &'static str, key: &'static str| [rec[0], rec[1], rec[2], rec[3], k, key];
    assert_eq!(at(&doc, &rec).arr().len(), 2);
    near(&doc, &at_level("0", "x"), 2.0);
    near(&doc, &at_level("0", "mean_pct"), 95.0);
    near(&doc, &at_level("0", "cv_pct"), 100.0 * 50f64.sqrt() / 95.0);
    near(&doc, &at_level("1", "mean_pct"), 80.0);
    // a spike is not a standard: it does not move the line and has no accuracy
    near(&doc, &["curves", "0", "b"], 100.0);
    assert_eq!(line(&csv, "A,k1,").split(',').nth(9), Some(""));
    assert_eq!(note_of(line(&csv, "A,k1,")), "ok");
    assert_eq!(warn, ["warn.flow.curve.limits"]); // an exact line: its ICH limits are about zero
}

#[test]
fn a_blank_matrix_is_zero_and_what_cannot_be_compared_is_said() {
    let (mut r, mut s) = curve();
    r += "empty,A,0,no_peak\nk1,A,300,ok\nk2,A,300,ok\nhigh,A,1200,ok\nu,A,100,ok\n";
    s += "empty,,,sample,\nk1,4,ng/mL,spike,empty\nk2,4,ng/mL,spike,gone\n";
    s += "high,10,ng/mL,spike,u\nu,,,sample,\n";
    let (doc, _, warn) = run(&[], &r, &s);
    let rec = at(&doc, &["curves", "0", "checks", "recovery"]);
    near(rec, &["0", "samples", "0", "unspiked"], 0.0);
    near(rec, &["0", "samples", "0", "pct"], 75.0);
    assert_eq!(at(rec, &["0", "n"]).f64(), Some(2.0));
    assert_eq!(at(rec, &["0", "measured"]).f64(), Some(1.0));
    assert_eq!(*at(rec, &["0", "samples", "1", "pct"]), Value::Null);
    near(rec, &["1", "samples", "0", "pct"], 110.0);
    let said = reasons(&doc);
    assert!(said.contains(&("no_recovery".into(), "unspiked_not_found".into())));
    assert!(said.iter().any(|l| l.0 == "spike_outside_range"));
    assert!(warn.contains(&"warn.flow.curve.range".into()), "{warn:?}");
}

#[test]
fn a_spike_needs_its_added_amount_and_its_matrix() {
    let (r, s) = curve();
    for row in ["k,,ng/mL,spike,u", "k,0,ng/mL,spike,u", "k,2,ng/mL,spike,"] {
        let got = super::super::curve_text(&[], r.as_bytes(), format!("{s}{row}\n").as_bytes());
        assert_eq!(got.unwrap_err().key, "err.flow.curve.row", "{row}");
    }
}

#[test]
fn spikes_named_in_the_parameters_are_the_rows_of_the_table() {
    let (mut r, mut s) = curve();
    r += "u,A,100,ok\nk,A,290,ok\n";
    s += "u,,,sample,\n";
    let as_param = [("spikes", r#"[["k",2,"u"]]"#)];
    let (doc, csv, _) = run(&as_param, &r, &s);
    near(
        &doc,
        &["curves", "0", "checks", "recovery", "0", "mean_pct"],
        95.0,
    );
    assert!(line(&csv, "A,k,").starts_with("A,k,spike,"));
    for bad in [
        r#"[["s1",2,"u"]]"#,
        r#"[["k",0,"u"]]"#,
        r#"[["k",2,""]]"#,
        "{}",
    ] {
        let p = [("spikes".to_string(), Value::Str(bad.into()))];
        let got = super::super::curve_text(&p, r.as_bytes(), s.as_bytes());
        assert_eq!(got.unwrap_err().key, "err.flow.curve.param", "{bad}");
    }
}
