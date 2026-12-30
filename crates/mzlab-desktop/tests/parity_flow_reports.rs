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

// The tracks of the emerging-signals report: the same bytes from the library, the CLI and the desktop route.
fn history() -> Vec<u8> {
    let cell = |state: &str| {
        if state == "absent" {
            json!(null)
        } else {
            json!(5)
        }
    };
    let row = |id: u32, uid: &str, a: &str, b: &str| {
        json!({"id":id,"row_uid":uid,"evidence":"proof","level":null,"mz":300.1,"rt":5.0,"polarity":"+","adduct":"[M+H]+",
               "cells":[{"state":a,"area":cell(a),"apex":5.0},{"state":b,"area":cell(b),"apex":5.1}]})
    };
    let (r1, r2) = (
        row(1, "x1", "detected", "absent"),
        row(2, "x2", "absent", "detected"),
    );
    let measure = |r: &serde_json::Value| json!({"id":r["id"],"cells":r["cells"]});
    serde_json::to_vec(&json!({
        "files":[
            {"file_uid":"2e730cdb1b58629f74ae","campaign":"a","role":"sample","sample_exclusion":""},
            {"file_uid":"977593d903f5cef7db13","campaign":"b","role":"sample","sample_exclusion":""}],
        "settings":{"campaigns":["a","b"]},
        "attrib":{"schema":"attrib/1","files":[
            {"file":"run-1","file_uid":"2e730cdb1b58629f74ae"},
            {"file":"run-10","file_uid":"977593d903f5cef7db13"}],
            "rows":[r1,r2],"measures":[measure(&r1),measure(&r2)]}
    }))
    .unwrap()
}

#[test]
fn emerging_map_matches_cli_and_desktop() {
    let input = history();
    let expected = mzlab_feat::flow_reports::emerging_map(&input).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&expected).unwrap();
    assert_eq!(doc["tracks"].as_array().unwrap().len(), 1, "{expected}");
    let tmp = tempfile::tempdir().unwrap();
    let (path, out) = (tmp.path().join("in.json"), tmp.path().join("out.json"));
    std::fs::write(&path, &input).unwrap();
    let args = [
        "flow",
        "report",
        "--inputs",
        path.to_str().unwrap(),
        "--map",
        "--out",
        out.to_str().unwrap(),
    ]
    .map(String::from);
    let cli = mzlab_cli::execute(&args);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert_eq!(std::fs::read_to_string(out).unwrap(), expected);
    let Answer::Text(rpc) = State::new()
        .rpc("flow/reports", &json!({"op":"map"}), &input)
        .unwrap()
    else {
        panic!("expected the tracks");
    };
    assert_eq!(rpc, expected);
}

/// The page of the app posts the report input as the body, so `op` and `run` travel in the query of the route (`flow/lazy/flow-reports-desktop.js`):
/// that path must answer what `rpc` answers, and `op=progress` and `op=cancel` must reach the same batch.
#[test]
fn the_route_with_the_body_of_the_post_answers_what_rpc_answers() {
    let state = State::new();
    let input = example("blank");
    let want = reports(&state, &input);
    let got = mzlab_desktop::protocol::handle_body(&state, "flow/reports", "", &input);
    assert_eq!(got.status, 200);
    assert_eq!(String::from_utf8(got.body).unwrap(), want);

    let asked = mzlab_desktop::protocol::handle_body(&state, "flow/reports", "op=progress", &[]);
    assert_eq!(asked.status, 200);
    let seen: serde_json::Value = serde_json::from_slice(&asked.body).unwrap();
    assert_eq!(seen, progress(&state));

    // the tracks of the emerging-signals report take the same route with op=map
    let tracks = history();
    let expected = mzlab_feat::flow_reports::emerging_map(&tracks).unwrap();
    let mapped = mzlab_desktop::protocol::handle_body(&state, "flow/reports", "op=map", &tracks);
    assert_eq!(mapped.status, 200);
    assert_eq!(String::from_utf8(mapped.body).unwrap(), expected);

    // what each report misses, with op=ready: the readiness of the engine, and no batch starts
    let before = progress(&state);
    let ready = mzlab_desktop::protocol::handle_body(&state, "flow/reports", "op=ready", &input);
    assert_eq!(ready.status, 200);
    let expected = mzlab_feat::flow_reports::run(&input).unwrap();
    assert_eq!(String::from_utf8(ready.body).unwrap(), expected);
    assert_eq!(progress(&state), before);

    // a body that is not a report input: the key of the engine, never an empty answer
    let bad = mzlab_desktop::protocol::handle_body(&state, "flow/reports", "", b"{}");
    assert_eq!(bad.status, 400);
    assert!(String::from_utf8_lossy(&bad.body).contains("error_key"));
}
