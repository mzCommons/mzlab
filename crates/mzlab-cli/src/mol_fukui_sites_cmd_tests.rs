//! `mol fukui-sites`: the bytes of `tests/dati/fukui_sites.json` (the app route and the interp `.wasm` check the same file), the table form and the exit codes.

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

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/dati/fukui_sites.json")).unwrap()
}

fn args(flag: bool) -> Vec<String> {
    let mut a = vec![
        "mol".into(),
        "fukui-sites".into(),
        path("fukui_sites_input.json"),
        "--reactivity".into(),
        path("fukui_sites_reatt.json"),
    ];
    if flag {
        a.push("--json".into());
    }
    a
}

#[test]
fn the_json_is_the_pinned_answer_and_every_number_is_a_prediction() {
    let o = execute(&args(true));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(text(&o).trim_end(), fixture()["json"].as_str().unwrap());
    let v: serde_json::Value = serde_json::from_str(&text(&o)).unwrap();
    assert_eq!(v["schema"], "fukui-sites/1");
    assert_eq!(v["kind"], "prediction");
    assert_eq!(v["rows"][0]["classes"][0]["rank_pred"], 1);
}

#[test]
fn the_table_is_the_default_and_has_one_line_per_class() {
    let o = execute(&args(false));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(text(&o), fixture()["table"].as_str().unwrap());
    assert_eq!(text(&o).lines().count(), 4, "a header and three classes");
}

#[test]
fn a_change_that_is_not_an_electrophilic_attack_is_not_in_the_table() {
    let t = text(&execute(&args(false)));
    assert!(!t.contains("dealkylation"), "{t}");
    assert!(
        t.contains("not validated here"),
        "the halogenation warns: {t}"
    );
}

#[test]
fn the_options_and_the_bad_files_give_the_documented_codes() {
    assert_eq!(run(&["mol", "fukui-sites", "--help"]).code, 0);
    assert_eq!(
        run(&["mol", "fukui-sites", &path("fukui_sites_input.json")]).code,
        2,
        "the reactivity is needed"
    );
    assert_eq!(
        run(&[
            "mol",
            "fukui-sites",
            &path("fukui_sites_input.json"),
            "--reactivity",
            &path("fukui_sites_input.json")
        ])
        .code,
        2,
        "a sites/1 is not a reatt/1"
    );
    let o = run(&[
        "mol",
        "fukui-sites",
        "/nonexistent/s.json",
        "--reactivity",
        &path("fukui_sites_reatt.json"),
    ]);
    assert_eq!(o.code, 4, "a missing file");
}
