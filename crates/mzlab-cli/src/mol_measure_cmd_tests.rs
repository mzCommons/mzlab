//! `mzlab-cli mol measure`: the same bytes as the engine function and the fixture of `tests/dati/descriptors_disegno.json`, and the exit codes.
use crate::execute;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn tmp(name: &str, body: &str) -> String {
    let p = std::env::temp_dir().join(format!("mol_descr_{}_{name}", std::process::id()));
    std::fs::write(&p, body).unwrap();
    p.to_str().unwrap().to_string()
}

#[test]
fn the_command_prints_the_function_json() {
    let fx: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/dati/descriptors_disegno.json"
        ))
        .unwrap(),
    )
    .unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let mut extended = c["request"].clone();
        extended["sidebar"] = true.into();
        let text = extended.to_string();
        let path = tmp("sidebar.json", &text);
        let got = run(&["mol", "measure", &path]);
        let expected = mzlab_feat::chem::descriptors::descriptors_json(&text).unwrap();
        assert_eq!(got.code, 0, "{}", got.stderr);
        assert!(expected.contains("\"sidebar\":"));
        assert_eq!(got.stdout, format!("{expected}\n").as_bytes());
        let req = c["request"].to_string();
        let p = tmp("req.json", &req);
        let o = run(&["mol", "measure", &p]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let want = mzlab_feat::chem::descriptors::descriptors_json(&req).unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
        assert_eq!(want, c["descriptors"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn errors_have_their_exit_codes() {
    for a in [
        vec!["mol", "measure"],
        vec!["mol", "measure", "a", "b"],
        vec!["mol", "measure", "--nope"],
        vec!["mol", "measure", "/no/such/file.json"],
    ] {
        assert_eq!(run(&a).code, crate::exit::usage_or_missing(&a), "{a:?}");
    }
    assert_eq!(run(&["mol", "measure", "--help"]).code, 0);
    let bad = tmp("bad.json", r#"{"molfile":"nonsense"}"#);
    let o = run(&["mol", "measure", &bad, "--json"]);
    assert_eq!(o.code, 4);
    let e: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(e["error_key"], "error.descr.molfile");
    let not_json = tmp("not.json", "{");
    assert_eq!(run(&["mol", "measure", &not_json]).code, 4);
}

#[test]
fn measure_sidebar_for_ions_matches_the_shared_engine() {
    for (s, change) in [("C[NH3+]", -1), ("CC(=O)[O-]", 1), ("C[N+](C)(C)C", 0)] {
        let mf = mzlab_mol::Mol::from_smiles(s).unwrap().to_molfile("");
        let req = serde_json::json!({"molfile":mf,"sidebar":true}).to_string();
        let path = tmp("ions.json", &req);
        let got = run(&["mol", "measure", &path]);
        let want = mzlab_feat::chem::descriptors::descriptors_json(&req).unwrap();
        assert_eq!(got.code, 0, "{}", got.stderr);
        assert_eq!(got.stdout, format!("{want}\n").as_bytes());
        let out: serde_json::Value = serde_json::from_str(&want).unwrap();
        let v = &out["sidebar"];
        if change == 0 {
            assert_eq!(v["reason"], "ambiguousIon");
            assert!(v["neutral"].is_null());
        } else {
            assert_eq!(v["neutral"]["hydrogenDelta"], change);
            assert_eq!(v["nitrogenRule"], true);
        }
    }
}
