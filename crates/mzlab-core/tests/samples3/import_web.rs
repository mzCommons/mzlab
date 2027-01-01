//! `sample import` of the table the site saved up to mzLab 1.4.3: the labels of the loading table go where the page writes them today. Invented values.

use super::import::{run, sample};
use mzlab_core::samples;
use serde_json::{json, Value};

fn run_adding(text: &str) -> Value {
    let input = json!({"files": [{"name": "a.mzML"}], "text": text, "add_columns": true});
    serde_json::from_str(&samples::route_all("import", &input.to_string()).unwrap()).unwrap()
}

#[test]
fn a_table_saved_by_the_site_of_1_4_3_imports_into_the_same_columns() {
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
