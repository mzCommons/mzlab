//! `name_preview`: the fields the parsers read from invented names, with spans; a number alone or a chemical formula gives no field.

use mzlab_core::samples::route_app;

fn fields(name: &str) -> Vec<(String, String)> {
    let out = route_app("name_preview", &format!("{{\"names\":[\"{name}\"]}}")).unwrap();
    out.split("{\"field\":\"")
        .skip(1)
        .map(|f| {
            let field = f.split('"').next().unwrap().to_string();
            let value = f
                .split("\"value\":\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string();
            (field, value)
        })
        .collect()
}

#[test]
fn what_the_parsers_read_and_what_they_leave() {
    let f = fields("BT02_S07_t0_rep2");
    assert!(f.contains(&("time".into(), "0".into())), "{f:?}");
    assert!(fields("20261213_Run_5").iter().all(|(k, _)| k != "time"));
    assert!(fields("H2O2").is_empty());
    assert!(fields("S 5mM").iter().all(|(k, _)| k != "time"));
    assert!(fields("S 5min")
        .iter()
        .any(|(k, v)| k == "time" && v == "5"));
    assert!(fields("QC01_POS")
        .iter()
        .any(|(k, v)| k == "role" && v == "qc"));
}

#[test]
fn the_bytes_are_stable_and_alphabetical() {
    let a = route_app("name_preview", "{\"names\":[\"S 30min\"]}").unwrap();
    assert!(a.starts_with("{\"previews\":[{\"fields\":[{\"field\":\"time\",\"rule\":\"time_token/time_of\",\"span\":"), "{a}");
    assert!(a.ends_with("\"file\":\"S 30min\"}]}"), "{a}");
}

#[test]
fn a_batch_keeps_its_series_and_a_conflict_stays_a_review() {
    let out = route_app("name_preview", r#"{"names":["AB_t5min","CD_t10min"]}"#).unwrap();
    assert!(out.contains("\"field\":\"series\""), "{out}");
    let c = route_app("name_preview", r#"{"names":["rinse_LQC"]}"#).unwrap();
    assert!(c.contains("\"status\":\"review\""), "{c}");
}

/// The replicate written as a word with a number is read with its span; a bare `R2`, a word that only starts with `rep` and a long number are left alone.
#[test]
fn a_replicate_word_with_a_number_is_read_and_a_bare_r2_is_not() {
    let rep = |name: &str| fields(name).into_iter().find(|(k, _)| k == "replicate");
    for (name, n) in [
        ("BT02_S07_t0_rep2", "2"),
        ("QC_Rep_02", "2"),
        ("S_replicate-3_x", "3"),
        ("S 10min repl 4", "4"),
        ("S_t5min(2)", "2"),
    ] {
        assert_eq!(rep(name).map(|r| r.1).as_deref(), Some(n), "{name}");
    }
    for name in [
        "S_R2",
        "S_t5min_r2",
        "reprise2",
        "S_rep",
        "S_rep20261213",
        "S_rep0",
        "H2O2",
        "S_xrep2",
    ] {
        assert!(rep(name).is_none(), "{name}");
    }
    // the span is the word with its number, in characters of the whole name
    let out = route_app("name_preview", r#"{"names":["BT02_S07_t0_rep2"]}"#).unwrap();
    assert!(
        out.contains("\"field\":\"replicate\",\"rule\":\"names/replicate\",\"span\":[12,16]"),
        "{out}"
    );
}

/// An identifier is read only when a word labels it; a bare number, a date, a sample code and a unit are left alone. A well needs a plate or a well word.
#[test]
fn a_labelled_identifier_is_read_and_a_bare_code_is_not() {
    let get = |name: &str, field: &str| {
        fields(name)
            .into_iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| v)
    };
    assert_eq!(get("Plate02_A01", "plate").as_deref(), Some("02"));
    assert_eq!(get("Plate02_A01", "well").as_deref(), Some("A01"));
    assert_eq!(get("20261213_Run_5", "run").as_deref(), Some("5"));
    assert_eq!(get("S_batch_3", "batch").as_deref(), Some("3"));
    assert_eq!(get("S_Lot-A12", "batch").as_deref(), Some("A12"));
    assert_eq!(get("S_vial7", "vial").as_deref(), Some("7"));
    assert_eq!(get("S_well_B04", "well").as_deref(), Some("B04"));
    for name in [
        "BT02_S07_t0_rep2",
        "STD_5_ng-mL",
        "S 5mM",
        "H2O2",
        "1_10",
        "S_A01",
        "S_runs",
        "S_lotus2",
        "S_plateau5",
        "S_batch",
        "S_run_x",
    ] {
        let f = fields(name);
        assert!(
            f.iter()
                .all(|(k, _)| !matches!(k.as_str(), "batch" | "plate" | "well" | "vial" | "run")),
            "{name}: {f:?}"
        );
    }
    // the span is the word with its value, in characters of the whole name
    let out = route_app("name_preview", r#"{"names":["x/Plate02_A01.mzML"]}"#).unwrap();
    assert!(
        out.contains("\"field\":\"plate\",\"rule\":\"names/labelled_id\",\"span\":[2,9]"),
        "{out}"
    );
    assert!(
        out.contains("\"field\":\"well\",\"rule\":\"names/labelled_id\",\"span\":[10,13]"),
        "{out}"
    );
}

#[test]
fn a_cads_name_proposes_the_end_of_adsorption() {
    assert!(fields("X_cads").contains(&("phase".into(), "adsorbed".into())));
    assert!(fields("X_scads").iter().all(|(k, _)| k != "phase"));
}
