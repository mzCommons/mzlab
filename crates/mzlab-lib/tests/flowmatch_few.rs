//! A short library record is left to the levels though it shares fewer ions than `min_shared` (#9520). Invented spectra.
#![cfg(feature = "flow")]

use mzlab_core::json::{parse, Value};
use mzlab_lib::flowmatch::{match_text, MatchJob};

/// Charge and ion mode of the records and the query.
const NEGATIVE: &str = "CHARGE=1-\nIONMODE=Negative";
const POSITIVE: &str = "CHARGE=1+\nIONMODE=Positive";

fn record(mode: &str, name: &str, mz: &str, peaks: &[&str]) -> String {
    format!(
        "BEGIN IONS\nTITLE={name}\nNAME={name}\nPEPMASS={mz}\n{mode}\n{}\nEND IONS\n",
        peaks.join("\n")
    )
}

fn names(mode: &str, lib: &str, min_shared: f64) -> Vec<String> {
    let query = record(mode, "Q", "300.1234", &["79.9 100", "97.0 80", "150.1 10"]);
    let params = vec![
        ("min_shared".to_string(), Value::Num(min_shared)),
        ("min_score".to_string(), Value::Num(0.6)),
        ("tol_da".to_string(), Value::Num(0.02)),
        ("precursor_ppm".to_string(), Value::Num(10.0)),
    ];
    let job = MatchJob {
        step: "spectra.match",
        algorithm: Some("spectral_entropy"),
        params: &params,
    };
    let text = match_text(
        &job,
        ("q.mgf", query.as_bytes()),
        ("lib.mgf", lib.as_bytes()),
    )
    .unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let hits = doc.get("hits").unwrap().arr();
    hits.iter()
        .map(|h| h.get("name").unwrap().str().unwrap().to_string())
        .collect()
}

#[test]
fn a_short_record_found_whole_is_kept_and_a_long_one_with_two_ions_is_not() {
    let short = record(NEGATIVE, "Short", "300.1234", &["79.9 100", "97.0 90"]);
    let long = record(
        NEGATIVE,
        "Long",
        "300.1234",
        &[
            "79.9 100", "97.0 90", "110 80", "120 80", "130 80", "140 80", "160 80",
        ],
    );
    let far = record(NEGATIVE, "Far", "300.1258", &["79.9 100", "97.0 90"]);
    let lib = format!("{short}{long}{far}");
    assert_eq!(names(NEGATIVE, &lib, 3.0), ["Short"]);
    // stricter gates of the user hold
    assert!(names(NEGATIVE, &lib, 4.0).is_empty());
}

#[test]
fn positive_mode_keeps_the_same_short_record_and_never_a_one_ion_match() {
    let short = record(POSITIVE, "Short", "300.1234", &["79.9 100", "97.0 90"]);
    assert_eq!(names(POSITIVE, &short, 3.0), ["Short"]);
    assert!(names(POSITIVE, &short, 4.0).is_empty());
    let one = record(POSITIVE, "One", "300.1234", &["79.9 100"]);
    assert!(names(POSITIVE, &one, 3.0).is_empty());
}
