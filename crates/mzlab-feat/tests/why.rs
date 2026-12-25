//! `why-missing/1` on invented tables and files: one test for each of the cases, and the answer when the run kept too little. Synthetic values only.

use mzlab_core::json::Value;
use mzlab_feat::table::{Aligned, ROLE_ADDUCT, ROLE_M};
use mzlab_feat::tp::{ST_TP, ST_UNEXPLAINED};
use mzlab_feat::why::{route, Peak, Signal};

mod why_common;
use why_common::*;

#[test]
fn no_signal_in_the_files() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 0.0,
            rt: f64::NAN,
        }),
        peaks: Some(vec![]),
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "no_signal");
    assert!(
        say(&v).starts_with("No signal at m/z 300.3000"),
        "{}",
        say(&v)
    );
}

#[test]
fn a_signal_under_the_floor_or_the_minimum_height() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 800.0,
            rt: 4.2,
        }),
        peaks: Some(vec![]),
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "below_floor");
    assert_eq!(v.get("value").and_then(Value::f64), Some(800.0));
    assert_eq!(
        v.get("limit").and_then(Value::f64),
        Some(1000.0),
        "the floor decides first"
    );
    k.signal = Some(Signal {
        height: 3000.0,
        rt: 4.2,
    });
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "below_floor");
    assert_eq!(
        v.get("limit").and_then(Value::f64),
        Some(5000.0),
        "then the minimum height"
    );
    assert_eq!(
        v.get("setting")
            .and_then(|s| s.get("param"))
            .and_then(Value::str),
        Some("min_height")
    );
}

#[test]
fn a_strong_trace_that_is_not_a_peak() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 9e4,
            rt: 4.2,
        }),
        peaks: Some(vec![]),
        ..Fake::default()
    };
    assert_eq!(case(&ask(&t, &NAMES, &request(""), &mut k)), "not_a_peak");
}

#[test]
fn a_peak_that_alignment_did_not_keep() {
    let t = table(ONE_ROW);
    let p = Peak {
        mz: 300.3001,
        rt: 7.5,
        height: 4e4,
        lobe: false,
    };
    let mut k = Fake {
        signal: None,
        peaks: Some(vec![p]),
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "not_aligned");
    assert_eq!(v.get("file").and_then(Value::str), Some("a.mzML"));
    assert_eq!(v.get("value").and_then(Value::f64), Some(4e4));
}

#[test]
fn an_ion_of_another_group() {
    let mut t = table(&[(200.1, 5.0, &[1e6, 2e6]), (250.0, 6.0, &[1e6, 1e6])]);
    t.member_start = vec![0, 2, 3];
    t.member_mz = vec![200.1, 300.3, 250.0];
    t.member_rt = vec![5.0, 5.0, 6.0];
    t.member_role = vec![ROLE_M, ROLE_ADDUCT, ROLE_M];
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "other_group");
    assert_eq!(v.get("group_row").and_then(Value::f64), Some(1.0));
    assert!(say(&v).contains("adduct ion of row 1"), "{}", say(&v));
}

/// Two samples and a blank; the filter keeps row 2 only, under the rule "three times the blank".
fn blanked() -> (Aligned, String) {
    let t = table(&[
        (300.3, 5.0, &[2e5, 2e5, 1e5]),
        (400.0, 6.0, &[1e6, 1e6, 0.0]),
    ]);
    let spec = esc(r#"{"filter":[{"rule":"blank","value":3}]}"#);
    let flt = format!("{{\"rows\":[2],\"origin\":{{\"spec\":\"{spec}\"}}}}");
    (t, request(&format!(",\"filter\":\"{}\"", esc(&flt))))
}

#[test]
fn a_row_the_blank_rule_took_out() {
    let (t, req) = blanked();
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    let v = ask(&t, &["s1.mzML", "s2.mzML", "blank.mzML"], &req, &mut k);
    assert_eq!(case(&v), "filtered", "{}", say(&v));
    assert_eq!(v.get("row").and_then(Value::f64), Some(1.0));
    assert_eq!(v.get("limit").and_then(Value::f64), Some(3.0));
    let ratio = v.get("value").and_then(Value::f64).unwrap();
    assert!(
        (ratio - 2.0).abs() < 1e-9,
        "the sample is twice the blank: {ratio}"
    );
    assert_eq!(
        v.get("setting")
            .and_then(|s| s.get("param"))
            .and_then(Value::str),
        Some("blank_ratio")
    );
}

#[test]
fn a_row_that_is_not_a_candidate_product() {
    let mut t = table(&[(300.3, 5.0, &[1e6, 2e6])]);
    t.tp.status = vec![ST_UNEXPLAINED];
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    let hyp = esc("{\"hypotheses\":[{\"mz\":150.0,\"formula\":\"C2H6\"}]}");
    let v = ask(
        &t,
        &NAMES,
        &request(&format!(",\"hypotheses\":\"{hyp}\"")),
        &mut k,
    );
    assert_eq!(case(&v), "not_candidate");
    assert_eq!(v.get("planned").and_then(Value::bool), Some(false));
    assert!(
        say(&v).contains("the plan did not look for it"),
        "{}",
        say(&v)
    );
}

#[test]
fn a_row_nothing_hides() {
    let mut t = table(&[(300.3, 5.0, &[1e6, 2e6])]);
    t.tp.status = vec![ST_TP];
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "present");
    assert_eq!(v.get("row").and_then(Value::f64), Some(1.0));
}

#[test]
fn what_the_run_did_not_keep_is_said() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(case(&v), "undecided");
    let missing: Vec<&str> = v
        .get("missing")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(missing, ["index", "detections"]);
    // the detection is there and found nothing: only the index is missing
    k.peaks = Some(vec![]);
    let v = ask(&t, &NAMES, &request(""), &mut k);
    let missing: Vec<&str> = v
        .get("missing")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(missing, ["index"]);
}

#[test]
fn the_ion_is_given_as_a_formula() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 0.0,
            rt: f64::NAN,
        }),
        peaks: Some(vec![]),
        ..Fake::default()
    };
    let v = ask(
        &t,
        &NAMES,
        "{\"formula\":\"C13H24N4O3S\",\"adduct\":\"[M+H]+\"}",
        &mut k,
    );
    let mz = v
        .get("query")
        .and_then(|q| q.get("mz"))
        .and_then(Value::f64)
        .unwrap();
    assert!((mz - 317.1642).abs() < 1e-3, "{mz}");
    assert_eq!(case(&v), "no_signal");
}

#[test]
fn a_request_without_an_ion_is_refused() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: None,
        peaks: None,
        ..Fake::default()
    };
    assert!(route(&t, &samples(&NAMES), "{\"ppm\":5}", &mut k).is_err());
    assert!(route(&t, &samples(&NAMES), "{\"mz\":-1}", &mut k).is_err());
}
