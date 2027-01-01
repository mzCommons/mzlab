//! `mol biot`: the input file and the `imported/1` list are the bytes of `tests/dati/biotransformer.json`, which the hr `.wasm` (tests/test_biot_wasm.py) and the
//! app route `feat/grafo` (crates/mzlab-desktop/tests/biot.rs) must give too; a plan with the list on the `imported` input gives the pinned registry; the exit codes
//! are the ones the help lists.

use crate::{execute, Outcome};

fn run(a: &[&str]) -> Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn text(o: &Outcome) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../tests/dati/biotransformer.json")).unwrap()
}

fn path(rel: &str) -> String {
    format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_input_file_is_the_fixture_and_json_wraps_it() {
    let fx = fixture();
    let spec = fx["export"]["cli"][0].as_str().unwrap();
    let want = fx["export"]["input"].as_str().unwrap();
    let o = run(&["mol", "biot", spec]);
    assert_eq!((o.code, text(&o).as_str()), (0, want), "{}", o.stderr);
    let j = run(&["mol", "biot", spec, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&text(&j)).unwrap();
    assert_eq!(v["schema"], "biot-input/1");
    assert_eq!(
        (v["id"].as_str(), v["input"].as_str()),
        (Some("parent"), Some(want))
    );
}

#[test]
fn the_output_gives_the_list_and_the_left_out_rows_go_to_standard_error() {
    let fx = fixture();
    let o = run(&["mol", "biot", &path(fx["read"]["file"].as_str().unwrap())]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        text(&o),
        format!("{}\n", fx["read"]["list"].as_str().unwrap())
    );
    assert_eq!(o.stderr, fx["read"]["notes"].as_str().unwrap());
}

#[test]
fn a_plan_with_the_list_gives_the_pinned_registry_from_the_csv_or_the_list() {
    use mzlab_core::budget::sha256_hex;
    let fx = fixture();
    let r = &fx["registry"];
    let d = std::env::temp_dir().join(format!("mzlab_biot_plan_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(
        d.join("parent.txt"),
        format!("{}\n", r["parent"].as_str().unwrap()),
    )
    .unwrap();
    let csv = std::fs::read(path(r["imported"].as_str().unwrap())).unwrap();
    std::fs::write(d.join("out.csv"), &csv).unwrap();
    std::fs::write(d.join("out.json"), fx["read"]["list"].as_str().unwrap()).unwrap();
    let mut got = Vec::new();
    for list in ["out.csv", "out.json"] {
        let plan = format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"parent.txt","type":"structure"}},{{"name":"{list}","type":"structure"}}],"steps":[{{"id":"g","step":"tp.generate@1","in":{{"parent":"file:parent.txt","imported":["file:{list}"]}},"params":{{}}}}]}}"#
        );
        crate::flow::run_plan(plan.as_bytes(), &d, &d.join("work"), 1, None).unwrap();
        got.push(std::fs::read(d.join("work/g.json")).unwrap());
    }
    assert_eq!(
        got[0], got[1],
        "the CSV and its imported/1 list give one registry"
    );
    assert_eq!(got[0].len() as u64, r["bytes"].as_u64().unwrap());
    assert_eq!(sha256_hex(&got[0]), r["sha256"].as_str().unwrap());
    let s = String::from_utf8(got[0].clone()).unwrap();
    assert!(s.contains("\"provenance\":\"BioTransformer; reaction=Hydroxylation; enzyme=CYP3A4"));
    assert!(s.contains("\"imported\":{\"lists\":1,\"rows\":6,\"kept\":3,\"skipped\":["));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_exit_codes_are_the_ones_the_help_lists() {
    let code = |a: &[&str]| run(a).code;
    // an isotope-labelled parent has no card, so nothing to export; a salt with no hydrogen has one since `mol parent` accepts it
    assert_eq!(code(&["mol", "biot", "smiles:[3H]C"]), 1);
    assert_eq!(code(&["mol", "biot", "smiles:[Na+].[Cl-]"]), 0);
    assert_eq!(code(&["mol", "biot"]), 2);
    assert_eq!(code(&["mol", "biot", "smiles:C(("]), 2);
    assert_eq!(code(&["mol", "biot", "smiles:CCO", "--bogus"]), 2);
    assert_eq!(code(&["mol", "biot", "/nonexistent/out.csv"]), 4);
    assert_eq!(
        code(&["mol", "biot", "smiles:CCO", "--out", "/nonexistent/d/x.csv"]),
        6
    );
    let bad = std::env::temp_dir().join(format!("mzlab_biot_bad_{}.csv", std::process::id()));
    std::fs::write(&bad, "a,b\n1,2\n").unwrap();
    let o = run(&["mol", "biot", bad.to_str().unwrap()]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("error.biot.columns"), "{}", o.stderr);
    let _ = std::fs::remove_file(&bad);
}
