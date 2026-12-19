//! `annot.hazard@1` through the plan runner on the invented snapshots of `tests/data/attributio/istantanee_sintetiche`: the executor writes the bytes of
//! `hazard_text`, the tier of a curated identity and the empty record of a row without a name, and a missing required snapshot is refused.

use mzlab_feat::flow_hazard::{hazard_text, Params};

const ANNOT: &str = r#"{"format":"annot/1","step":"annot.level@1","rows":[
{"id":"q1","level":"2a","name":"Betamine","entry":"BBBBBBBBBBBBBB-UHFFFAOYSA-N"},
{"id":"q2","level":"3","name":"Alphazol (herbicide)"},
{"id":"q3","level":"5"}]}"#;

fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/attributio/istantanee_sintetiche")
}

#[test]
fn the_step_runs_in_a_plan_and_writes_the_record_of_the_text_function() {
    let d = std::env::temp_dir().join(format!("mzlab_cli_hazard_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("annot.json"), ANNOT).unwrap();
    let names = [
        "compound_registry.csv",
        "registry_members.csv",
        "ecotox_curated.csv",
        "ecotox_structures.csv",
        "ecotox_values.csv",
        "ecosar_endpoints.csv",
    ];
    let mut files = Vec::new();
    for n in names {
        let b = std::fs::read(dir().join(n)).unwrap();
        std::fs::write(d.join(n), &b).unwrap();
        files.push((n, b));
    }
    let inputs: Vec<String> = names
        .iter()
        .map(|n| format!(r#"{{"name":"{n}","type":"library"}}"#))
        .collect();
    let snaps: Vec<String> = names.iter().map(|n| format!(r#""file:{n}""#)).collect();
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"annot.json","type":"annot"}},{}],"steps":[
        {{"id":"h","step":"annot.hazard@1","in":{{"annot":"file:annot.json","snapshots":[{}]}}}}]}}"#,
        inputs.join(","),
        snaps.join(",")
    );
    let (_, prov) =
        crate::flow::run_plan_cached(plan.as_bytes(), &d, &d.join("work"), 1, None, Some(false))
            .unwrap();
    assert!(!prov.contains("\"error\""), "{prov}");
    let made = String::from_utf8(std::fs::read(d.join("work/h.json")).unwrap()).unwrap();
    // with MZLAB_PARITA_HAZARD=<dir> the inputs and the output are kept there for the byte parity with the .wasm (tests/test_hazard_wasm.py)
    if let Some(out) = std::env::var_os("MZLAB_PARITA_HAZARD") {
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("annot.json"), ANNOT).unwrap();
        std::fs::write(out.join("h.json"), &made).unwrap();
        for (n, b) in &files {
            std::fs::write(out.join(n), b).unwrap();
        }
    }
    let named: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    assert_eq!(
        made,
        hazard_text(&Params::from_params(&[]), ANNOT.as_bytes(), &named).unwrap()
    );
    // the curated T1/T2 decisions of the invented snapshot, the caveat of Level 3 and no record for a row without a name
    assert!(made.contains("\"acute\":\"Acute 3\""), "{made}");
    assert!(
        made.contains("Level 3: hazard of the CSI:FingerID candidate"),
        "{made}"
    );
    assert!(
        made.contains("{\"id\":\"q3\",\"level\":\"5\",\"hazard\":null}"),
        "{made}"
    );
    assert!(
        made.contains("\"snapshots\":[{\"name\":\"compound_registry.csv\""),
        "{made}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_required_snapshot_or_a_wrong_text_is_refused() {
    let e = hazard_text(&Params::from_params(&[]), ANNOT.as_bytes(), &[]).unwrap_err();
    assert_eq!(e.key, "err.flow.hazard.missing");
    let reg = std::fs::read(dir().join("compound_registry.csv")).unwrap();
    let mem = std::fs::read(dir().join("registry_members.csv")).unwrap();
    let both: [(&str, &[u8]); 2] = [
        ("compound_registry.csv", &reg),
        ("registry_members.csv", &mem),
    ];
    let e = hazard_text(&Params::from_params(&[]), b"{\"format\":\"x\"}", &both).unwrap_err();
    assert_eq!(e.key, "err.flow.hazard.annot");
}
