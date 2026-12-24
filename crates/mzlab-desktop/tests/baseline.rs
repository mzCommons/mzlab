//! The route `feat/grafo` with `kind: "baseline"` gives the bytes of `tests/dati/baseline.json` (the estimate and the joined table), which
//! `mzlab-cli mol baseline --json` (crates/mzlab-cli/src/mol_baseline_cmd_tests.rs) and the molkit `.wasm` (tests/test_baseline_wasm.py) give too.

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

fn ask(request: serde_json::Value) -> Result<String, String> {
    match State::new().rpc(
        "feat/grafo",
        &json!({"kind": "baseline", "request": request}),
        &[],
    ) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key.to_string()),
    }
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn baseline_route_gives_the_bytes_of_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/baseline.json")).unwrap();
    let want = |k: &str, m: &str| fx[k][m].as_str().unwrap().to_string();
    let structures = read(fx["estimate"]["file"].as_str().unwrap());
    assert_eq!(
        ask(json!({"structures": structures})).unwrap(),
        want("estimate", "list")
    );
    let table = read(fx["table"]["file"].as_str().unwrap());
    assert_eq!(
        ask(json!({"structures": structures, "table": table, "id": "Feature"})).unwrap(),
        want("table", "out")
    );
    assert_eq!(
        ask(json!({"structures": "a,b\n1,2\n"})).unwrap_err(),
        "error.baseline.columns"
    );
}
