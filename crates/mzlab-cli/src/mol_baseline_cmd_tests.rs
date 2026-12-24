//! `mol baseline`: the bytes of `tests/dati/baseline.json` (the app route and the molkit `.wasm` give them too), the notes on standard error and the exit codes.

use crate::{execute, Outcome};

fn run(a: &[&str]) -> Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn path(rel: &str) -> String {
    format!("{}/../../tests/dati/{rel}", env!("CARGO_MANIFEST_DIR"))
}

fn text(o: &Outcome) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn the_estimate_is_the_json_and_the_left_out_rows_go_to_standard_error() {
    let o = run(&[
        "mol",
        "baseline",
        &path("baseline_structures.csv"),
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_str(&text(&o)).unwrap();
    assert_eq!(v["format"].as_str(), Some("baseline/1"));
    assert_eq!(v["kind"].as_str(), Some("prediction"));
    assert_eq!(v["structures"].as_array().unwrap().len(), 4);
    assert!(v["model"].as_str().unwrap().contains("Veith"));
    assert_eq!(o.stderr, "note: line 5 left out (no_smiles)\n");
}

#[test]
fn the_table_is_plain_text_and_the_structures_with_no_row_are_named() {
    let o = run(&[
        "mol",
        "baseline",
        &path("baseline_structures.csv"),
        "--table",
        &path("baseline_table.csv"),
        "--id",
        "Feature",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let out = text(&o);
    let lines: Vec<&str> = out.lines().map(str::trim_end).collect();
    assert_eq!(
        lines[0],
        "Feature,area,baseline_fish_lc50_mg_l_pred,baseline_logp_pred,baseline_provenance"
    );
    assert!(lines[1].starts_with("TP1,1200,"), "{}", lines[1]);
    assert!(
        o.stderr.contains("note: structure TP3 is not in the table"),
        "{}",
        o.stderr
    );
}

#[test]
fn the_same_bytes_as_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/baseline.json")).unwrap();
    let at = |k: &str| {
        format!(
            "{}/../../{}",
            env!("CARGO_MANIFEST_DIR"),
            fx[k]["file"].as_str().unwrap()
        )
    };
    let o = run(&["mol", "baseline", &at("estimate"), "--json"]);
    assert_eq!(
        text(&o).trim_end(),
        fx["estimate"]["list"].as_str().unwrap()
    );
    let j = run(&[
        "mol",
        "baseline",
        &at("estimate"),
        "--table",
        &at("table"),
        "--id",
        "Feature",
        "--json",
    ]);
    assert_eq!(text(&j).trim_end(), fx["table"]["out"].as_str().unwrap());
}

#[test]
fn the_exit_codes_are_the_ones_of_the_help() {
    assert_eq!(run(&["mol", "baseline", "--help"]).code, 0);
    assert_eq!(run(&["mol", "baseline", "/nonexistent/s.csv"]).code, 4);
    assert_eq!(run(&["mol", "baseline", "--bogus"]).code, 2);
    assert_eq!(run(&["mol", "baseline"]).code, 2);
    assert_eq!(
        run(&[
            "mol",
            "baseline",
            &path("baseline_structures.csv"),
            "--id",
            "x"
        ])
        .code,
        2,
        "--id without --table"
    );
    assert_eq!(
        run(&["mol", "baseline", &path("baseline_table.csv")]).code,
        2,
        "no SMILES column"
    );
}
