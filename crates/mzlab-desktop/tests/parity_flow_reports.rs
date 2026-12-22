//! Compare desktop RPC bytes with the synthetic CLI runs produced by the parity pytest.
use mzlab_desktop::{rpc::Answer, State};
use serde_json::json;

fn reports(state: &State, input: &[u8]) -> String {
    let Answer::Text(output) = state.rpc("flow/reports", &json!({}), input).unwrap() else {
        panic!("expected a report document");
    };
    output
}

#[test]
fn reports_use_the_shared_registry() {
    let state = State::new();
    let input = br#"{"schema":"flow-report-input/1","reports":{}}"#;
    let expected = mzlab_feat::flow_reports::run(input).unwrap();
    assert_eq!(reports(&state, input), expected);
    assert!(state.rpc("flow/reports", &json!({}), b"bad").is_err());
}

#[test]
#[ignore = "tests/test_flow_reports_parity.py provides the input and CLI bytes"]
fn full_and_partial_match_cli() {
    let dir = std::path::PathBuf::from(std::env::var_os("FLOW_PARITY").unwrap());
    let state = State::new();
    for case in ["ready", "partial"] {
        let input = std::fs::read(dir.join(format!("{case}.input"))).unwrap();
        let expected = std::fs::read(dir.join(format!("{case}.output"))).unwrap();
        assert!(
            reports(&state, &input).as_bytes() == expected,
            "desktop differs from CLI for {case}"
        );
    }
}
