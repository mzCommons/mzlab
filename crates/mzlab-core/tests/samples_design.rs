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
