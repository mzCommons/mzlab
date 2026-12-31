//! The design checks of `validate` (docs/agenti/samples-design.md): groups by series, experiment and reactor, wash blanks, re-injections,
//! dilution, volume and files with both polarities.

use mzlab_core::samples::{self, propose, validate, Sample};
use serde_json::Value;

fn many(names: &[&str]) -> Vec<Sample> {
    let v: Vec<(String, String, String)> = names
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    propose(&v)
}

fn confirmed(mut cs: Vec<Sample>) -> Vec<Sample> {
    cs.iter_mut().for_each(|c| c.time_confirmed = true);
    cs
}

fn codes(cs: &[Sample]) -> Vec<(&'static str, Option<usize>, String)> {
    validate(cs)
        .into_iter()
        .map(|a| (a.code, a.file, a.series))
        .collect()
}

fn tagged(name: &str, kind: &str, t: Option<f64>, experiment: &str, reactor: &str) -> Sample {
    let mut c = Sample::new(name, "", 1);
    c.kind = kind.into();
    c.set_time(t, "min");
    c.time_confirmed = true;
    c.experiment_id = experiment.into();
    c.reactor_id = reactor.into();
    c
}

fn found(cs: &[Sample], code: &str) -> Vec<(String, String)> {
    validate(cs)
        .into_iter()
        .filter(|w| w.code == code)
        .map(|w| (w.experiment, w.reactor))
        .collect()
}

#[test]
fn controls_of_another_experiment_or_reactor_are_no_controls() {
    let cs = vec![
        tagged("a0", "sample", Some(0.0), "E1", "R1"),
        tagged("a5", "sample", Some(5.0), "E1", "R1"),
        tagged("a10", "sample", Some(10.0), "E1", "R1"),
        tagged("ab", "blank", None, "E1", "R1"),
        tagged("ad", "dark", None, "E1", "R1"),
        // the same experiment on another reactor has a time zero and nothing else
        tagged("b0", "sample", Some(0.0), "E1", "R2"),
        tagged("b5", "sample", Some(5.0), "E1", "R2"),
        tagged("b10", "sample", Some(10.0), "E1", "R2"),
        // another experiment has no control at all
        tagged("c5", "sample", Some(5.0), "E2", "R1"),
        tagged("c10", "sample", Some(10.0), "E2", "R1"),
    ];
    assert_eq!(
        found(&cs, "noBlank"),
        [("E1".to_string(), "R2".to_string())]
    );
    assert_eq!(
        found(&cs, "noControls"),
        [("E2".to_string(), "R1".to_string())]
    );
    assert!(found(&cs, "noT0").iter().all(|g| g.0 != "E1"));
    let json = samples::validate_json(&validate(&cs));
    assert!(
        json.contains("\"experiment\":\"E2\",\"reactor\":\"R1\""),
        "{json}"
    );
}

#[test]
fn a_control_that_names_no_experiment_is_shared() {
    let cs = vec![
        tagged("a0", "sample", Some(0.0), "E1", ""),
        tagged("a5", "sample", Some(5.0), "E1", ""),
        tagged("a10", "sample", Some(10.0), "E1", ""),
        tagged("b0", "sample", Some(0.0), "E2", ""),
        tagged("b5", "sample", Some(5.0), "E2", ""),
        tagged("b10", "sample", Some(10.0), "E2", ""),
        tagged("blank", "blank", None, "", ""),
        tagged("dark", "dark", None, "", ""),
    ];
    assert!(found(&cs, "noBlank").is_empty() && found(&cs, "noControls").is_empty());
}

#[test]
fn a_wash_is_no_reference_blank() {
    let mut cs = confirmed(many(&["t0", "t5", "t10", "blank", "X_dark"]));
    assert!(codes(&cs)
        .iter()
        .all(|c| c.0 != "noBlank" && c.0 != "washBlankOnly"));
    cs[3].blank_kind = Some("wash".into());
    let got = codes(&cs);
    assert!(got.contains(&("washBlankOnly", None, String::new())));
    assert!(!got.iter().any(|c| c.0 == "noBlank"));
    cs[3].blank_kind = Some("procedure".into());
    assert!(codes(&cs).iter().all(|c| c.0 != "washBlankOnly"));
}

#[test]
fn a_reinjection_is_no_time_point_and_no_replicate() {
    let mut cs = confirmed(many(&["t0", "S-t5", "S-t5 (2)", "blank", "X_dark"]));
    cs[1].sample_id = "S1".into();
    cs[2].sample_id = "S1".into();
    cs[2].reinjection = true;
    let got = codes(&cs);
    assert!(got.iter().any(|c| c.0 == "onePoint"));
    assert!(got.iter().all(|c| c.0 != "replicates"));
}

#[test]
fn dilution_and_volume_are_checked() {
    use samples::Cell;
    let mut cs = confirmed(many(&["t0", "S-t5", "S-t10", "blank", "X_dark"]));
    cs[1].set_extra("Dilution", Cell::Number(10.0));
    cs[2].set_extra("dilution", Cell::Number(10.0));
    assert_eq!(found(&cs, "dilutionMixed").len(), 1); // the time zero has none
    cs[0].set_extra("dilution", Cell::Text("1".into()));
    assert!(found(&cs, "dilutionMixed").is_empty());
    cs[2].set_extra("dilution", Cell::Text("zero".into()));
    cs[0].set_extra("volume", Cell::Number(-2.0));
    let bad: Vec<_> = validate(&cs)
        .into_iter()
        .filter(|w| w.code.ends_with("Invalid"))
        .map(|w| (w.code, w.file, w.column))
        .collect();
    assert_eq!(
        bad,
        [
            ("volumeInvalid", Some(0), "volume".to_string()),
            ("dilutionInvalid", Some(2), "dilution".to_string())
        ]
    );
    assert!(samples::validate_json(&validate(&cs)).ends_with("\"blocking\":true}"));
}

#[test]
fn a_file_with_both_polarities_is_flagged_and_keeps_the_flag() {
    let mut cs = confirmed(many(&["t0", "S-t5", "S-t10", "blank", "X_dark"]));
    cs[1].file_data = Some(samples::FileData {
        polarity_mixed: true,
        ..Default::default()
    });
    let got = codes(&cs);
    assert!(got.contains(&("mixedPolarity", Some(1), String::new())));
    let table = samples::Table {
        samples: cs,
        columns: Vec::new(),
    };
    let back =
        samples::table_from_json(samples::table_to_json(&table).as_bytes()).expect("round trip");
    assert!(back.samples[1]
        .file_data
        .as_ref()
        .is_some_and(|d| d.polarity_mixed));
    assert!(back.samples[2].file_data.is_none());
}

#[test]
fn the_file_binding_tells_a_polarity_switching_file() {
    let table = samples::Table {
        samples: vec![Sample::new("a.mzML", "", 1), Sample::new("b.mzML", "", 2)],
        columns: Vec::new(),
    };
    let input = format!(
        r#"{{"samples":{},"file":[{{"name":"a.mzML","polarity":[1,-1]}},{{"name":"b.mzML","polarity":[-1]}}]}}"#,
        samples::table_to_json(&table)
    );
    let out = samples::from_file(&input).expect("binding");
    let back = samples::table_from_json(
        serde_json::from_str::<Value>(&out).unwrap()["samples"]
            .to_string()
            .as_bytes(),
    )
    .expect("table");
    let (a, b) = (&back.samples[0], &back.samples[1]);
    assert_eq!((a.polarity, b.polarity), (None, Some(-1)));
    assert!(a.file_data.as_ref().is_some_and(|d| d.polarity_mixed));
    assert!(b.file_data.as_ref().is_some_and(|d| !d.polarity_mixed));
}

/// Six files of one experiment, all of one method; `edit` changes what the headers say.
fn headers(edit: impl Fn(&mut Vec<samples::FileData>)) -> Vec<Sample> {
    let mut cs = confirmed(many(&["t0", "S-t5", "S-t10", "S-t20", "blank", "X_dark"]));
    let one = samples::FileData {
        instrument: "Model A".into(),
        method: "scan.meth".into(),
        mz: Some((100.0, 800.0)),
        ..Default::default()
    };
    let mut all = vec![one; cs.len()];
    edit(&mut all);
    for (c, d) in cs.iter_mut().zip(all) {
        c.polarity = Some(1);
        c.file_data = Some(d);
    }
    cs
}

fn on_files(cs: &[Sample], code: &str) -> Vec<(Option<usize>, String)> {
    let all = validate(cs).into_iter().filter(|w| w.code == code);
    all.map(|w| (w.file, w.column)).collect()
}

#[test]
fn a_file_of_another_instrument_method_or_range_is_flagged() {
    let same = headers(|d| d[1].method = r"D:\Methods\SCAN.meth".into());
    for code in ["instrumentMixed", "methodMixed", "rangeMixed"] {
        assert!(on_files(&same, code).is_empty(), "{code}");
    }
    let cs = headers(|d| {
        d[0].instrument = "Model B".into();
        d[2].method = "other.meth".into();
        d[3].mz = Some((50.0, 300.0));
        // a slightly wider range still measures the same ions, and a header that says nothing is no difference
        d[4].mz = Some((80.0, 900.0));
        d[5] = samples::FileData::default();
    });
    // the first file departs from the others: the value most files have is the reference
    assert_eq!(
        on_files(&cs, "instrumentMixed"),
        [(Some(0), "instrument".into())]
    );
    assert_eq!(on_files(&cs, "methodMixed"), [(Some(2), "method".into())]);
    assert_eq!(on_files(&cs, "rangeMixed"), [(Some(3), "mz".into())]);
}

#[test]
fn methods_are_compared_inside_one_polarity_and_one_experiment() {
    let mut cs = headers(|d| (3..6).for_each(|i| d[i].method = "other.meth".into()));
    assert_eq!(on_files(&cs, "methodMixed").len(), 3);
    (3..6).for_each(|i| cs[i].polarity = Some(-1));
    assert!(on_files(&cs, "methodMixed").is_empty());
    (3..6).for_each(|i| cs[i].polarity = Some(1));
    (0..6).for_each(|i| cs[i].experiment_id = if i < 3 { "E1" } else { "E2" }.into());
    assert!(on_files(&cs, "methodMixed").is_empty());
}

#[test]
fn a_mass_and_an_amount_concentration_do_not_compare() {
    let mut cs = confirmed(many(&["std a", "std b", "std c", "t0", "S-t5", "blank"]));
    for (i, unit) in [(0, "mg/L"), (1, "ng/mL"), (2, "nM")] {
        cs[i].kind = "std".into();
        cs[i].conc = Some(5.0);
        cs[i].unit = Some(unit.into());
    }
    assert_eq!(
        on_files(&cs, "concUnitMixed"),
        [(Some(2), "concentration_unit".into())]
    );
    cs[2].unit = Some("ppb".into());
    assert!(on_files(&cs, "concUnitMixed").is_empty());
}

#[test]
fn files_of_two_experiments_are_no_replicates_of_each_other() {
    let mut cs = vec![
        tagged("a5", "sample", Some(5.0), "E1", ""),
        tagged("b5", "sample", Some(5.0), "E2", ""),
        tagged("a5 again", "sample", Some(5.0), "E1", ""),
    ];
    samples::number_replicates(&mut cs);
    assert_eq!(
        cs.iter().map(|c| c.replicate).collect::<Vec<_>>(),
        [1, 1, 2]
    );
}

fn check(rows: Vec<Sample>, file: &str) -> Value {
    let table = samples::Table {
        samples: rows,
        columns: Vec::new(),
    };
    let input = format!(
        r#"{{"samples":{},"file":{file}}}"#,
        samples::table_to_json(&table)
    );
    serde_json::from_str(&samples::route_all("check", &input).unwrap()).unwrap()
}

#[test]
fn the_check_gives_a_file_to_one_row_or_to_none() {
    let rows = || {
        confirmed(many(&[
            "a_t0.mzML",
            "a_t5.mzML",
            "a_t10.mzML",
            "blank.mzML",
            "dark.mzML",
        ]))
    };
    let clean = check(rows(), "[]");
    assert_eq!(
        (clean["schema"].as_str(), clean["status"].as_str()),
        (Some("sample-check/1"), Some("ok"))
    );
    // two rows of one name: the entry is not given to the first of them
    let mut twice = rows();
    twice[2].file = "a_t5.mzML".into();
    let v = check(twice, r#"[{"name":"a_t5.mzML","polarity":[1]}]"#);
    assert_eq!(v["unmatched"], serde_json::json!([0]));
    assert_eq!(v["status"], "blocked"); // duplicateKey
    assert!(v["samples"]["samples"][1]["polarity"].is_null());
    // two copies of one file: the row keeps what the first one says
    let v = check(
        rows(),
        r#"[{"name":"a_t5.mzML","polarity":[1]},{"name":"a_t5.mzML","polarity":[-1]}]"#,
    );
    assert_eq!(v["unmatched"], serde_json::json!([1]));
    assert_eq!(v["status"], "warnings");
    assert_eq!(v["samples"]["samples"][1]["polarity"], 1);
}

/// Two courses with the same times and the same file names in two folders: the row order of the table changes neither the groups nor what is said.
#[test]
fn the_order_of_the_rows_changes_no_group_of_two_overlapping_courses() {
    let mut rows = Vec::new();
    for e in ["E1", "E2"] {
        for t in [0.0, 5.0, 10.0] {
            rows.push(tagged(&format!("t{t}.mzML"), "sample", Some(t), e, ""));
        }
    }
    rows.push(tagged("blank.mzML", "blank", None, "E1", ""));
    let said = |mut rows: Vec<Sample>| {
        samples::number_replicates(&mut rows);
        assert!(rows.iter().all(|c| c.replicate == 1));
        let mut all: Vec<_> = validate(&rows)
            .into_iter()
            .map(|w| {
                let name = w.file.map(|i| rows[i].experiment_id.clone());
                (w.code, w.experiment, w.reactor, name)
            })
            .collect();
        mzlab_core::sortc::slice_ord(&mut all);
        all
    };
    let first = said(rows.clone());
    assert!(first.iter().any(|w| w.0 == "noBlank" && w.1 == "E2"));
    assert!(!first.iter().any(|w| w.0 == "noBlank" && w.1 == "E1"));
    for by in [2, 3, 5] {
        rows.rotate_left(by);
        rows.swap(0, by);
        assert_eq!(said(rows.clone()), first);
    }
}
