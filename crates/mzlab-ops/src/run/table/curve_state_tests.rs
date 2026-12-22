//! The value state and the S/N of every concentration row of `quant.curve@1` (AU-3): `detected`, `below_loq`, `absent` and `na`, and the S/N of the peak.

use super::tests::{exact, line, note_of, run};
use super::*;

/// The `state` and `sn` of a row, the last two fields.
fn state_sn(line: &str) -> (&str, &str) {
    let mut f = line.rsplit(',');
    let sn = f.next().unwrap_or("");
    (f.next().unwrap_or(""), sn)
}

#[test]
fn every_row_has_a_state_and_the_s_n_of_its_peak() {
    let (r, s) = exact();
    let (doc, csv, _) = run(&[], &r, &s);
    assert!(CSV_HEAD.ends_with(",note,state,sn\n"));
    for pt in doc
        .get("curves")
        .unwrap()
        .at(0)
        .unwrap()
        .get("points")
        .unwrap()
        .arr()
    {
        assert_eq!(pt.get("state").and_then(Value::str), Some("detected"));
        let (x, sn) = (
            pt.get("x").and_then(Value::f64).unwrap(),
            pt.get("sn").and_then(Value::f64).unwrap(),
        );
        assert_eq!(sn, 6.0 * x);
    }
    // a number under the range is `below_loq`; the others were measured, and a peak without a value in the S/N column leaves it empty
    assert_eq!(state_sn(line(&csv, "A,b,blank,")), ("below_loq", ""));
    assert_eq!(state_sn(line(&csv, "A,u2,")), ("detected", ""));
    assert_eq!(state_sn(line(&csv, "A,s2,")), ("detected", "12"));
}

#[test]
fn a_sample_without_a_peak_or_without_a_row_has_its_own_state() {
    let (r, mut s) = exact();
    // u3: the integration found no peak (flag no_peak, S/N kept as evidence); u4 is in the standards table but not in the responses
    let mut r: String = r
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                format!("{l},peak\n")
            } else {
                format!("{l},ok\n")
            }
        })
        .collect();
    r += "u3,A,,,2.5,no_peak\n";
    s += "u3;;;;sample\nu4;;;;sample\n";
    let (_, csv, _) = run(&[], &r, &s);
    assert_eq!(state_sn(line(&csv, "A,u3,")), ("absent", "2.5"));
    assert_eq!(note_of(line(&csv, "A,u3,")), "no_response");
    assert_eq!(state_sn(line(&csv, "A,u4,")), ("na", ""));
    assert_eq!(note_of(line(&csv, "A,u4,")), "no_response");
}

#[test]
fn an_excluded_unknown_or_qc_is_marked_and_logged_not_silently_kept() {
    let (r, s) = exact();
    // q1 is a QC; v1 has a response but no row in the standards table
    let r = format!("{r}q1,A,600,,\nv1,A,600,,\n");
    let s = format!("{s}q1;QC1;10;ng/mL;qc\n");
    let (doc, csv, warn) = run(
        &[("exclude", "A|u1|bad vial;A|q1|carry-over;A|v1|dropped")],
        &r,
        &s,
    );
    for id in ["u1", "q1", "v1"] {
        assert_eq!(
            note_of(line(&csv, &format!("A,{id},"))),
            "excluded_by_user",
            "{id}"
        );
        let logged = doc.get("log").unwrap().arr().iter().filter(|l| {
            l.get("reason").and_then(Value::str) == Some("excluded_by_user")
                && l.get("sample").and_then(Value::str) == Some(id)
        });
        assert_eq!(logged.count(), 1, "{id}");
    }
    assert!(warn.contains(&"warn.flow.curve.excluded".to_string()));
}

#[test]
fn an_excluded_internal_standard_peak_gives_no_ratio_and_is_logged() {
    let (r, s) = exact();
    let r = r
        .lines()
        .map(|l| {
            if l.starts_with("sample") {
                l.to_string()
            } else {
                format!("{l}\n{}", l.replacen(",A,", ",IS,", 1))
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (doc, csv, _) = run(&[("istd", "IS"), ("exclude", "IS|u1|clogged")], &r, &s);
    assert_eq!(note_of(line(&csv, "A,u1,")), "no_istd");
    let logged = doc.get("log").unwrap().arr().iter().any(|l| {
        l.get("reason").and_then(Value::str) == Some("excluded_by_user")
            && l.get("analyte").and_then(Value::str) == Some("IS")
            && l.get("sample").and_then(Value::str) == Some("u1")
    });
    assert!(logged, "the exclusion of the IS peak is in the log");
}

#[test]
fn an_exclusion_of_a_row_with_no_response_is_still_logged() {
    let (r, mut s) = exact();
    // u4 is in the standards table but has no response row; `*` names every analyte
    s += "u4;;;;sample\n";
    let (doc, csv, warn) = run(&[("exclude", "A|u4|no injection;*|u1|bad vial")], &r, &s);
    for id in ["u4", "u1"] {
        let logged = doc.get("log").unwrap().arr().iter().filter(|l| {
            l.get("reason").and_then(Value::str) == Some("excluded_by_user")
                && l.get("sample").and_then(Value::str) == Some(id)
        });
        assert_eq!(logged.count(), 1, "{id}");
    }
    assert_eq!(note_of(line(&csv, "A,u1,")), "excluded_by_user");
    assert!(warn.contains(&"warn.flow.curve.excluded".to_string()));
}

#[test]
fn a_negative_concentration_is_under_the_range_too() {
    let (r, s) = exact();
    // area 50 under the intercept of 100: -1 ng/mL, the lowest standard is 1
    let r = r.replace("b,A,100,,", "b,A,50,,");
    let (_, csv, _) = run(&[], &r, &s);
    assert_eq!(note_of(line(&csv, "A,b,blank,")), "negative");
    assert_eq!(state_sn(line(&csv, "A,b,blank,")), ("below_loq", ""));
}
