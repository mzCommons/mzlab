//! Contract regression tests for `flow_reports::input::project` across all `attrib::STATES` (#8979).
//! Verifies measured zero, confirmed non-detection (`absent`), missing acquired areas, and unavailable acquisitions without changing the schema.

use super::*;
use mzlab_core::json::parse;
use mzlab_core::samples::{self, Sample, Table};

fn req_for(signals: &[(&str, &str)]) -> (Value, Vec<String>) {
    let mut s_vec = Vec::new();
    let mut files = Vec::new();
    let mut cells = Vec::new();
    let mut uids = Vec::new();
    for (i, (state, area)) in signals.iter().enumerate() {
        let mut s = Sample::new(&format!("t{i}.mzML"), "", (i + 1) as u32);
        s.kind = "sample".into();
        s.sample_id = format!("S{i}");
        s.time_min = Some((i as f64) * 10.0);
        let uid = file_uid(&s);
        files.push(format!(r#"{{"file":"{}","file_uid":"{uid}"}}"#, s.file));
        cells.push(format!(r#"{{"state":"{state}","area":{area}}}"#));
        uids.push(uid);
        s_vec.push(s);
    }
    let table = samples::table_to_json(&Table {
        samples: s_vec,
        columns: vec![],
    });
    let text = format!(
        r#"{{"schema":"flow-report-input/1","reports":{{}},
"provenance":{{"schema":"prov/1","plan_sha256":"test"}},
"samples":{table},"quantities":{{}},
"attrib":{{"schema":"attrib/1","files":[{}],
"rows":[{{"id":1,"row_uid":"r1","evidence":"e1","level":"2a","name":"Synth"}}],
"measures":[{{"id":1,"cells":[{}]}}]}}}}"#,
        files.join(","),
        cells.join(",")
    );
    (parse(text.as_bytes()).unwrap(), uids)
}

fn cell_of<'a>(doc: &'a Value, uid: &str) -> &'a Value {
    doc.get("rows")
        .unwrap()
        .arr()
        .first()
        .unwrap()
        .get("cells")
        .unwrap()
        .arr()
        .iter()
        .find(|c| c.get("file_uid").and_then(Value::str) == Some(uid))
        .expect("cell by file_uid")
}

#[test]
fn five_time_series_keeps_measured_zero_absent_and_unavailable_distinct() {
    let (req, uids) = req_for(&[
        ("detected", "125.5"),
        ("detected", "0"),
        ("absent", "null"),
        ("not acquired", "null"),
        ("detected", "42.0"),
    ]);
    let p = project(&req, "prov").unwrap();
    assert!(p.usable);
    assert!(p.incomplete, "not acquired marks the input incomplete");
    let doc = parse(p.json.as_bytes()).unwrap();

    let expect = |i: usize, acq: &str, sig: &str, area: Option<f64>, excl: &str| {
        let c = cell_of(&doc, &uids[i]);
        assert_eq!(c.get("acquisition").and_then(Value::str), Some(acq));
        assert_eq!(c.get("signal").and_then(Value::str), Some(sig));
        assert_eq!(c.get("area").and_then(Value::f64), area);
        assert_eq!(
            c.get("detection_exclusion").and_then(Value::str),
            Some(excl)
        );
    };
    expect(0, "acquired", "detected", Some(125.5), "");
    expect(1, "acquired", "detected", Some(0.0), "");
    expect(2, "acquired", "absent", None, "");
    expect(3, "not acquired", "not acquired", None, "not acquired");
    expect(4, "acquired", "detected", Some(42.0), "");
}

#[test]
fn all_seven_attrib_states_preserve_acquisition_and_null_semantics() {
    let cases = [
        ("detected", "null", "acquired", "missing", true),
        ("targeted", "0", "acquired", "targeted", false),
        ("filled", "0", "acquired", "filled", false),
        ("absent", "null", "acquired", "", false),
        ("not acquired", "null", "not acquired", "not acquired", true),
        ("error", "null", "error", "error", true),
        (
            "not processed",
            "null",
            "not processed",
            "not processed",
            true,
        ),
    ];
    for (state, area, want_acq, want_excl, want_incomplete) in cases {
        let (req, uids) = req_for(&[(state, area)]);
        let p = project(&req, "prov").unwrap();
        assert_eq!(p.incomplete, want_incomplete, "{state}");
        assert_eq!(p.usable, !want_incomplete, "{state}");
        let doc = parse(p.json.as_bytes()).unwrap();
        let c = cell_of(&doc, &uids[0]);
        assert_eq!(c.get("acquisition").and_then(Value::str), Some(want_acq));
        assert_eq!(c.get("signal").and_then(Value::str), Some(state));
        assert_eq!(
            c.get("detection_exclusion").and_then(Value::str),
            Some(want_excl)
        );
        let want_area = (area == "0").then_some(0.0);
        assert_eq!(c.get("area").and_then(Value::f64), want_area, "{state}");
    }
}

#[test]
fn numeric_area_on_absent_or_unavailable_state_and_unknown_state_are_rejected() {
    for bad in [
        ("absent", "0"),
        ("absent", "1.5"),
        ("not acquired", "0"),
        ("error", "0"),
        ("not processed", "0"),
        ("unknown", "null"),
    ] {
        let (req, _) = req_for(&[bad]);
        assert!(project(&req, "prov").is_err(), "{bad:?}");
    }
}
