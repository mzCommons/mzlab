//! The numbers of a methods text against an invented run: the text mzLab writes passes, a number the run does not have is named, and the ways to write
//! the same number are the same number.

use super::{check, facts};
use crate::methods::methods_text;
use mzlab_core::json::{parse, Value};

const RUN: &[u8] = include_bytes!("../../../../tests/golden/feat/methods-run-report.json");
const SAMPLES: &[u8] =
    br#"{"schema":"samples/1","samples":[{"file":"a.mzML","kind":"sample","time_min":0},
{"file":"b.mzML","kind":"sample","time_min":45},{"file":"c.mzML","kind":"blank"}]}"#;

/// The unknown numbers of `text`.
fn unknown(text: &str) -> Vec<String> {
    let v = parse(check(RUN, Some(SAMPLES), text).unwrap().as_bytes()).unwrap();
    let list = v.get("unknown").unwrap().arr();
    let ok = matches!(v.get("ok"), Some(Value::Bool(true)));
    assert_eq!(ok, list.is_empty());
    let value = |u: &Value| u.get("value").unwrap().str().unwrap().to_string();
    list.iter().map(value).collect()
}

#[test]
fn the_text_and_the_facts_of_mzlab_pass() {
    assert!(unknown(&methods_text(&[], RUN).unwrap()).is_empty());
    let facts = facts(RUN, Some(SAMPLES)).unwrap();
    assert!(
        facts.contains("Roles of the 3 files: 1 blank, 2 sample"),
        "{facts}"
    );
    assert!(facts.contains("Times (min): 0, 45"), "{facts}");
    assert!(unknown(&facts).is_empty(), "{:?}", unknown(&facts));
}

#[test]
fn an_invented_number_is_named_with_its_line() {
    let text = "Peaks were detected with a minimum S/N of 3.\nThe m/z tolerance was 7.5 ppm.";
    assert_eq!(unknown(text), ["7.5"]);
    let answer = check(RUN, None, text).unwrap();
    assert!(
        answer.contains("\"line\":\"The m/z tolerance was 7.5 ppm.\""),
        "{answer}"
    );
    assert_eq!(unknown("a width of 0.05-0.9 min"), ["0.9"]);
    assert_eq!(unknown("mzLab 0.9.2"), ["0.9.2"]);
    assert_eq!(unknown("features.detect@8"), ["features.detect@8"]);
    // without the sample list the run does not know its times
    assert!(check(RUN, None, "at 45 min")
        .unwrap()
        .contains("\"ok\":false"));
}

#[test]
fn the_same_number_in_another_form_is_known() {
    for text in [
        "floor of 20,000 counts",
        "floor of 2e4 counts",
        "a gap of 0.10 min",
        "a gap of 0.1min (10%)",
        "MS2 spectra on a C18 column, step `features.detect@1`",
        "mzLab 0.9.1 (commit 0123456789abcdef)",
        "samples taken at 0 and 45 min, a.mzML first",
        "1. Detection\n2. Alignment\n3. Search",
    ] {
        assert!(unknown(text).is_empty(), "{text}: {:?}", unknown(text));
    }
    // a list marker out of order is a number like any other
    assert_eq!(unknown("88. Detection"), ["88"]);
}

#[test]
fn many_unknown_numbers_are_counted_and_cut() {
    let text: Vec<String> = (100..150).map(|n| format!("value {n}")).collect();
    let v = parse(check(RUN, None, &text.join("\n")).unwrap().as_bytes()).unwrap();
    assert_eq!(v.get("unknown_total").and_then(Value::f64), Some(50.0));
    assert_eq!(v.get("unknown").unwrap().arr().len(), 20);
}

#[test]
fn a_record_that_is_not_a_run_is_refused() {
    assert!(check(b"{\"schema\":\"prov/1\"}", None, "").is_err());
    assert!(facts(RUN, Some(b"no")).is_err());
}
