//! `sample import` of the table the site saved up to mzLab 1.4: the labels of the loading table go where the page writes them today. Invented values.

use super::import::{run, sample};
use mzlab_core::samples;
use serde_json::{json, Value};

fn run_adding(text: &str) -> Value {
    let input = json!({"files": [{"name": "a.mzML"}], "text": text, "add_columns": true});
    serde_json::from_str(&samples::route_all("import", &input.to_string()).unwrap()).unwrap()
}

#[test]
fn a_table_saved_by_the_site_of_1_4_imports_into_the_same_columns() {
    let text = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t\
        Comment\tDilution factor\tInjection volume (µL)\tReplicate\tVial / position\tOperator\tInstrument\tPolarity\tAcquisition date/time\ttime\n\
        a.mzML\tsample\t10\tmin\t\t\t\tno\tfirst run\t2\t5\tR1\tA1\top\tinst\tpos\t2026-12-01\tlate\n";
    let d = run_adding(text);
    assert_eq!(d["report"]["status"], "complete");
    let s = sample(&d, "a.mzML");
    assert_eq!(
        (s["time"].as_f64(), s["time_confirmed"].as_bool()),
        (Some(10.0), Some(false))
    );
    assert_eq!(
        (s["note"].as_str(), s["acquired"].as_str()),
        (Some("first run"), Some("2026-12-01"))
    );
    assert!(s["polarity"].is_null(), "the typed label is not the field");
    assert_eq!(
        s["extra"],
        serde_json::json!({"dilution": 2, "injection_volume": 5, "instrument": "inst", "operator": "op", "polarity_label": "pos",
            "replicate_label": "R1", "time column": "late", "vial": "A1"})
    );
    let names: Vec<&str> = d["samples"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(
        !names
            .iter()
            .any(|n| ["Comment", "Replicate", "Dilution factor"].contains(n)),
        "{names:?}"
    );
    let volume = d["samples"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "injection_volume")
        .unwrap();
    assert_eq!(
        (volume["kind"].as_str(), volume["unit"].as_str()),
        (Some("number"), Some("µL"))
    );
}

/// A column the user named like what a label writes keeps both, and nothing is refused.
#[test]
fn a_column_of_the_user_named_like_a_preset_keeps_its_own_values() {
    let text = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t\
        Comment\tnote\tDilution factor\tdilution\n\
        a.mzML\tsample\t10\tmin\t\t\t\tyes\tfirst\tsecond\t2\t3\n";
    let d = run_adding(text);
    assert_eq!(d["report"]["status"], "complete");
    let s = sample(&d, "a.mzML");
    assert_eq!(s["note"].as_str(), Some("first"));
    assert_eq!(
        s["extra"],
        serde_json::json!({"dilution": 2, "dilution column": 3, "note column": "second"})
    );
}

/// Without `add_columns` a column of the user's own is logged and left out, as any unknown one is.
#[test]
fn a_column_of_the_user_named_like_a_preset_follows_add_columns() {
    let text = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t\
        Comment\tnote\n\
        a.mzML\tsample\t10\tmin\t\t\t\tyes\tfirst\tsecond\n";
    let d = run(&["a.mzML"], text);
    assert_eq!(sample(&d, "a.mzML")["note"].as_str(), Some("first"));
    assert!(sample(&d, "a.mzML")["extra"]["note column"].is_null());
    let ignored = d["report"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["what"] == "ignored_column" && c["from"] == "note");
    assert!(ignored, "{}", d["report"]);
}

/// Today's export starts like the old table: a column it declares keeps its name.
#[test]
fn a_declared_column_named_like_a_preset_is_not_moved() {
    let text = "# mzlab-columns: [{\"name\":\"Comment\",\"kind\":\"text\"}]\n\
        filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\tComment\n\
        a.mzML\tsample\t10\tmin\t\t\t\tyes\tmine\n";
    let d = run(&["a.mzML"], text);
    let s = sample(&d, "a.mzML");
    assert_eq!(s["extra"]["Comment"].as_str(), Some("mine"));
    assert!(s["note"].as_str().unwrap_or_default().is_empty(), "{s}");
}

/// A table with only the volume the site saved, 5 microlitres for `a.mzML`.
const VOLUME: &str = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t\
    Injection volume (µL)\na.mzML\tsample\t10\tmin\t\t\t\tyes\t5\n";

/// `samples/1` of `a.mzML` with the column `injection_volume` already declared (`unit`: its JSON member, may be empty).
fn with_volume(unit: &str, value: &str) -> Value {
    let text = format!("# mzlab-columns: [{{\"name\":\"injection_volume\",\"kind\":\"number\"{unit}}}]\nfile\tinjection_volume\na.mzML\t{value}\n");
    run(&["a.mzML"], &text)["samples"].clone()
}

fn over(samples: &Value, text: &str) -> mzlab_core::error::Result<String> {
    let input = json!({"samples": samples, "text": text, "add_columns": true});
    samples::route_all("import", &input.to_string())
}

#[test]
fn a_volume_in_microlitres_is_never_read_in_another_unit() {
    // the column is in millilitres, or says no unit: 5 would become 5 mL
    for unit in [",\"unit\":\"mL\"", ""] {
        let err = over(&with_volume(unit, "0.02"), VOLUME).unwrap_err();
        assert_eq!(err.key, "error.badCsv", "{unit:?}");
    }
    // microlitres, however written, take the number as it is
    for unit in ["µL", "uL", "μL"] {
        let before = with_volume(&format!(",\"unit\":\"{unit}\""), "20");
        let d: Value = serde_json::from_str(&over(&before, VOLUME).unwrap()).unwrap();
        assert_eq!(
            sample(&d, "a.mzML")["extra"]["injection_volume"],
            5,
            "{unit}"
        );
    }
}

#[test]
fn a_column_in_millilitres_does_not_write_over_the_one_in_microlitres() {
    let before = with_volume(",\"unit\":\"µL\"", "20");
    let text = "file\tinjection_volume (mL)\na.mzML\t0.005\n";
    let d: Value = serde_json::from_str(&over(&before, text).unwrap()).unwrap();
    let extra = &sample(&d, "a.mzML")["extra"];
    assert_eq!(extra["injection_volume"], 20);
    assert_eq!(extra["injection_volume (mL)"], 0.005);
}

/// A column the user added under another name of a fixed field is theirs: the role, the time and the concentration stay.
#[test]
fn a_column_of_the_user_named_like_a_fixed_field_does_not_refuse_the_table() {
    let text = "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t\
        type\tRole\tsample_type\ttime_min\tdose\n\
        a.mzML\tsample\t10\tmin\t2\tmg/L\t\tyes\triver\tSample\tgrab\t99\t7\n";
    let d = run_adding(text);
    assert_eq!(d["report"]["status"], "complete", "{}", d["report"]);
    let s = sample(&d, "a.mzML");
    assert_eq!(
        (
            s["kind"].as_str(),
            s["time"].as_f64(),
            s["concentration"].as_f64()
        ),
        (Some("sample"), Some(10.0), Some(2.0))
    );
    assert_eq!(
        s["extra"],
        json!({"Role column": "Sample", "dose column": 7, "sample_type column": "grab", "time_min column": 99, "type column": "river"})
    );
    // without `add_columns` they are logged and left out, and the table still opens
    let d = run(&["a.mzML"], text);
    assert_eq!(sample(&d, "a.mzML")["kind"].as_str(), Some("sample"));
    assert!(sample(&d, "a.mzML")["extra"]["type column"].is_null());
}

/// A role word in such a column that says another role than `sample_type`: nothing is chosen for the user, and the error names both.
#[test]
fn a_column_of_the_user_that_says_another_role_refuses_the_table() {
    for (header, role, word) in [
        ("type", "sample", "blank"),
        ("role", "blank", "QC"),
        ("kind", "blank", "wash"),
        ("type", "", "std"),
    ] {
        let text = format!(
            "filename\tsample_type\ttime\ttime_unit\tconcentration\tconcentration_unit\treplicate\ttime_confirmed\t{header}\n\
            a.mzML\t{role}\t10\tmin\t\t\t\tyes\t{word}\n"
        );
        let input = json!({"files": [{"name": "a.mzML"}], "text": text, "add_columns": true});
        let err = samples::route_all("import", &input.to_string()).unwrap_err();
        assert_eq!(err.key, "error.badCsv", "{header} {role} {word}");
        let said = format!("{err:?}");
        assert!(said.contains(&format!("sample_type / {header}")), "{said}");
    }
}
