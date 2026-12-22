//! Compare desktop RPC with the CLI in every Rust run and with all twelve engines in the cross-client test.
use mzlab_desktop::{rpc::Answer, State};
use serde_json::json;

fn reports(state: &State, input: &[u8]) -> String {
    let Answer::Text(output) = state.rpc("flow/reports", &json!({}), input).unwrap() else {
        panic!("expected a report document");
    };
    output
}

fn progress(state: &State) -> serde_json::Value {
    let Answer::Text(text) = state
        .rpc("flow/reports", &json!({"op":"progress"}), &[])
        .unwrap()
    else {
        panic!("missing progress");
    };
    serde_json::from_str(&text).unwrap()
}

#[test]
fn reports_use_the_shared_registry() {
    let state = State::new();
    let input = br#"{"schema":"flow-report-input/1","reports":{}}"#;
    let expected = mzlab_feat::flow_reports::run(input).unwrap();
    assert_eq!(reports(&state, input), expected);
    assert!(state.rpc("flow/reports", &json!({}), b"bad").is_err());
    assert_eq!(progress(&state)["running"], false);
    assert_eq!(progress(&state)["run"], 2);
    assert!(state
        .rpc("flow/reports", &json!({"op":"cancel"}), &[])
        .is_err());
    assert_eq!(reports(&state, input), expected);
    assert_eq!(progress(&State::new())["run"], 0);
}

// The blank report needs a known injection order and a blank. Change only
// the second role to exercise both readiness states with the same signals.
fn example(role: &str) -> Vec<u8> {
    use mzlab_core::samples::{table_to_json, Sample, Table};
    let mut first = Sample::new("run-1", "", 1);
    first.sample_id = "p".into();
    first.kind = "sample".into();
    let mut second = Sample::new("run-10", "", 2);
    second.sample_id = "background".into();
    second.kind = role.into();
    let table = table_to_json(&Table {
        samples: vec![first, second],
        columns: vec![],
    });
    let samples: serde_json::Value = serde_json::from_str(&table).unwrap();
    serde_json::to_vec(&json!({
        "schema":"flow-report-input/1","reports":{"blank":{}},
        "provenance":{"schema":"prov/1","plan_sha256":"synthetic"},
        "samples":samples,
        "attrib":{"schema":"attrib/1","files":[
            {"file":"run-1","file_uid":"2e730cdb1b58629f74ae"},
            {"file":"run-10","file_uid":"977593d903f5cef7db13"}],
            "rows":[{"id":7,"row_uid":"r","evidence":"proof","level":null}],
            "measures":[{"id":7,"cells":[{"state":"detected","area":5},{"state":"detected","area":2}]}]}
    })).unwrap()
}

fn compare(state: &State, input: &[u8], expected: &[u8], case: &str, count: usize) {
    let actual = reports(state, input);
    assert!(
        actual.as_bytes() == expected,
        "desktop differs from CLI for {case}"
    );
    let doc: serde_json::Value = serde_json::from_str(&actual).unwrap();
    let nodes = doc["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), count);
    for node in nodes {
        assert_eq!(node["status"], case);
        assert!(!node["payload"].is_null());
    }
    let status = progress(state);
    assert_eq!(status["running"], false);
    assert_eq!(status["cancelled"], false);
    assert_eq!(status["done"], count);
    assert_eq!(status["total"], count);
}

#[test]
fn full_and_partial_match_cli() {
    let state = State::new();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("input.json");
    for (case, role) in [("ready", "blank"), ("partial", "sample")] {
        let input = example(role);
        std::fs::write(&path, &input).unwrap();
        let out = tmp.path().join(format!("{case}.json"));
        let args = [
            "flow",
            "report",
            "--inputs",
            path.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ]
        .map(String::from);
        let cli = mzlab_cli::execute(&args);
        assert_eq!(cli.code, 0, "{}", cli.stderr);
        compare(&state, &input, &std::fs::read(out).unwrap(), case, 1);
        if let Some(root) = std::env::var_os("FLOW_PARITY") {
            let dir = std::path::PathBuf::from(root);
            let input = std::fs::read(dir.join(format!("{case}.input"))).unwrap();
            let expected = std::fs::read(dir.join(format!("{case}.output"))).unwrap();
            compare(&state, &input, &expected, case, 12);
        }
    }
}
