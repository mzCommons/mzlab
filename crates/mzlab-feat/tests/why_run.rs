//! `why-missing/1` says what the run really did: the limits it used, its window, its products and controls, the files its rules count. Synthetic values only.

use mzlab_core::json::Value;
use mzlab_feat::table::CELL_FILLED;
use mzlab_feat::tp::{NOTE_T0, ST_CONTROL, ST_TP};
use mzlab_feat::why::{route, Peak, Signal, Used};

mod why_common;
use why_common::*;

/// The limits of the answer are the ones the detection ran with: a floor or a minimum height typed by the user wins over the estimates of the file.
#[test]
fn the_limits_are_those_the_detection_ran_with() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 9000.0,
            rt: 4.2,
        }),
        peaks: Some(vec![]),
        used: Some(Used {
            floor: 2000.0,
            min_height: 20000.0,
            unit: false,
        }),
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(
        case(&v),
        "below_floor",
        "above the estimate, under the value typed"
    );
    assert_eq!(v.get("limit").and_then(Value::f64), Some(20000.0));
    k.signal = Some(Signal {
        height: 1500.0,
        rt: 4.2,
    });
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(v.get("limit").and_then(Value::f64), Some(2000.0));
}

/// A run at unit resolution reads the m/z in Da: with no tolerance the window is 0.5 Da, and the sentence says it in Da.
#[test]
fn at_unit_resolution_the_window_is_in_da() {
    let mut t = table(&[(300.6, 5.0, &[1e6, 2e6])]);
    let unit = |floor, min_height| {
        Some(Used {
            floor,
            min_height,
            unit: true,
        })
    };
    let mut k = Fake {
        signal: Some(Signal {
            height: 0.0,
            rt: f64::NAN,
        }),
        peaks: Some(vec![]),
        used: unit(100.0, 500.0),
    };
    let v = ask(&t, &NAMES, "{\"mz\":300.3}", &mut k);
    assert_eq!(
        case(&v),
        "present",
        "0.3 Da away is the same ion: {}",
        say(&v)
    );
    let da = |v: &Value| v.get("query").and_then(|q| q.get("da")?.f64());
    assert_eq!(da(&v), Some(0.5));
    t.mz[0] = 310.0;
    let v = ask(&t, &NAMES, "{\"mz\":300.3,\"da\":0.4}", &mut k);
    assert_eq!(da(&v), Some(0.4));
    assert!(say(&v).contains("m/z 300.30 (±0.4 Da)"), "{}", say(&v));
    k.used = None;
    let v = ask(&t, &NAMES, "{\"mz\":300.3}", &mut k);
    assert_eq!(da(&v), None);
    assert!(say(&v).contains("(±5 ppm)"), "{}", say(&v));
}

/// A peak that is in no row: a side lobe names the setting that drops it, any other peak the nearest row.
#[test]
fn a_peak_in_no_row_says_why() {
    let t = table(&[(300.303, 7.6, &[1e6, 2e6])]);
    let p = Peak {
        mz: 300.3001,
        rt: 7.5,
        height: 4e4,
        lobe: true,
    };
    let mut k = Fake {
        peaks: Some(vec![p]),
        ..Fake::default()
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert!(say(&v).contains("side lobe"), "{}", say(&v));
    let set = v.get("setting").unwrap();
    assert_eq!(set.get("step").and_then(Value::str), Some("ali"));
    assert_eq!(
        set.get("param").and_then(Value::str),
        Some("drop_artefacts")
    );
    assert_eq!(v.get("row").and_then(Value::f64), None);
    k.peaks = Some(vec![Peak { lobe: false, ..p }]);
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert_eq!(v.get("row").and_then(Value::f64), Some(1.0));
    assert!(
        say(&v).contains("The nearest row is row 1 (m/z 300.3030, 7.60 min)"),
        "{}",
        say(&v)
    );
    assert!(v.get("setting").and_then(|s| s.get("step")).is_none());
}

/// Small intensities keep three digits, or the sentence would compare 0 with 0.
#[test]
fn small_intensities_keep_their_digits() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 0.0123,
            rt: 4.2,
        }),
        peaks: Some(vec![]),
        used: Some(Used {
            floor: 0.25,
            min_height: 1.0,
            unit: false,
        }),
    };
    let v = ask(&t, &NAMES, &request(""), &mut k);
    assert!(
        say(&v).contains("small: 0.0123 at 4.20 min in a.mzML, under the noise floor 0.250"),
        "{}",
        say(&v)
    );
}

/// The ion of the molecule counts as searched with the adduct of the plan.
#[test]
fn the_molecule_of_the_run_is_searched_with_its_adduct() {
    let t = table(ONE_ROW);
    let mut k = Fake {
        signal: Some(Signal {
            height: 0.0,
            rt: f64::NAN,
        }),
        peaks: Some(vec![]),
        ..Fake::default()
    };
    let parent = esc("{\"formula\":\"C13H24N4O3S\",\"adduct\":\"[M+Na]+\"}");
    let hyp = esc("{\"polarity\":1,\"hypotheses\":[]}");
    let mut planned = |mz: f64| {
        let r = format!("{{\"mz\":{mz},\"hypotheses\":\"{hyp}\",\"parent\":\"{parent}\"}}");
        ask(&t, &NAMES, &r, &mut k)
            .get("planned")
            .and_then(Value::bool)
    };
    assert_eq!(planned(339.1461), Some(true));
    assert_eq!(planned(317.1642), Some(false));
}

/// An adduct the table does not hold is refused by its name, never left out of the search without a word.
#[test]
fn an_unknown_adduct_of_the_molecule_is_refused() {
    let t = table(ONE_ROW);
    let parent = esc("{\"formula\":\"C13H24N4O3S\",\"adduct\":\"[M+XYZ]+\"}");
    let r = format!("{{\"mz\":339.1461,\"parent\":\"{parent}\"}}");
    let e = route(&t, &samples(&NAMES), &r, &mut Fake::default()).expect_err("refused");
    assert_eq!(e.key, "err.adduct.unknown");
}

/// The table of the products numbers its rows again: the filter that fits it is its own view, never the one of the plain table.
#[test]
fn the_table_of_the_products_has_its_own_filter() {
    let mut t = table(&[(300.3, 5.0, &[1e6, 2e6])]);
    t.tp.status = vec![ST_TP];
    let mut k = Fake::default();
    let view = |rows: &str| esc(&format!("{{\"rows\":[{rows}]}}"));
    let ask_with = |k: &mut Fake, plain: &str, products: &str| {
        let extra = format!(
            ",\"filter\":\"{}\",\"filter_products\":\"{}\"",
            view(plain),
            view(products)
        );
        ask(&t, &NAMES, &request(&extra), k)
    };
    assert_eq!(case(&ask_with(&mut k, "7", "1")), "present");
    assert_eq!(case(&ask_with(&mut k, "1", "7")), "filtered");
}

/// A row as strong in a control names the control and how many times its area the treated files have.
#[test]
fn a_control_row_says_the_ratio() {
    let mut t = table(&[(300.3, 5.0, &[2e5, 3e5, 1e5])]);
    t.tp.status = vec![ST_CONTROL];
    t.tp.notes = vec![NOTE_T0];
    t.tp.params.ratio = 5.0;
    let v = ask(
        &t,
        &["run_t0.mzML", "run_t30.mzML", "blank.mzML"],
        &request(""),
        &mut Fake::default(),
    );
    assert_eq!(case(&v), "filtered");
    assert!(
        say(&v).contains("is 1.5 times the one at time 0, and the products need 5 times"),
        "{}",
        say(&v)
    );
    assert_eq!(v.get("value").and_then(Value::f64), Some(1.5));
}

/// Three samples and a filled cell: the rule of the files counts what the detection found, never the areas the filling added.
#[test]
fn a_filled_gap_is_not_a_file_with_a_peak() {
    let mut t = table(&[(300.3, 5.0, &[2e5, 3e5]), (400.0, 6.0, &[1e6, 1e6])]);
    t.state[1] = CELL_FILLED;
    let ask_rule = |rule: &str| {
        let flt = format!("{{\"rows\":[2],\"origin\":{{\"spec\":\"{}\"}}}}", esc(rule));
        ask(
            &t,
            &NAMES,
            &request(&format!(",\"filter\":\"{}\"", esc(&flt))),
            &mut Fake::default(),
        )
    };
    let v = ask_rule(r#"{"filter":[{"rule":"min_detected","value":2}]}"#);
    assert!(
        say(&v).contains("found it in 1 file and the rule needs 2"),
        "{}",
        say(&v)
    );
    assert_eq!(v.get("value").and_then(Value::f64), Some(1.0));
    let v = ask_rule(r#"{"filter":[{"rule":"min_height","value":20000}]}"#);
    assert!(
        say(&v).contains("its height is 10000, under the minimum 20000"),
        "{}",
        say(&v)
    );
    let blank = ["a.mzML", "blank.mzML"];
    let flt = r#"{"rows":[1],"origin":{"spec":"{\"filter\":[{\"rule\":\"min_detected\",\"value\":2}]}"}}"#;
    let asked = request(&format!(",\"filter\":\"{}\"", esc(flt)));
    let two = table(&[(100.0, 1.0, &[1e6, 1e6]), (300.3, 5.0, &[2e5, 3e5])]);
    let v = ask(&two, &blank, &asked, &mut Fake::default());
    assert!(
        say(&v).contains("found it in 1 file (and in 1 blank or dark, not counted) and the rule"),
        "{}",
        say(&v)
    );
}

/// A run of transitions has no index and no detection: the sentence says that no precursor is there, and is never empty.
#[test]
fn an_undecided_answer_has_a_sentence() {
    let mut t = table(ONE_ROW);
    let v = ask(&t, &NAMES, &request(""), &mut Fake::default());
    assert!(
        say(&v).contains("did not keep the index and the detections"),
        "{}",
        say(&v)
    );
    t.q3 = vec![100.0];
    let v = ask(&t, &NAMES, "{\"mz\":300.3}", &mut Fake::default());
    assert_eq!(case(&v), "undecided");
    assert!(
        say(&v).contains("none has its precursor at m/z 300.30"),
        "{}",
        say(&v)
    );
}
