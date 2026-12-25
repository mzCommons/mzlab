//! The route `feat/grafo` with `kind: "biot"` gives the bytes of `tests/dati/biotransformer.json`: the BioTransformer input file of a parent (as a JSON card or as
//! plain SMILES text) and the `imported/1` list of an output file. The same fixture is checked against `mzlab-cli mol biot` (crates/mzlab-cli/src/mol_biot_cmd_tests.rs)
//! and the hr `.wasm` (tests/test_biot_wasm.py).

#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::State;
use serde_json::json;

#[test]
fn biot_route_gives_the_bytes_of_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/biotransformer.json")).unwrap();
    let st = State::new();
    for req in fx["export"]["requests"].as_array().unwrap() {
        let got = text(
            st.rpc("feat/grafo", &json!({"kind": "biot", "request": req}), &[])
                .unwrap(),
        );
        assert_eq!(got, fx["export"]["input"].as_str().unwrap(), "{req}");
    }
    let csv = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/dati/biotransformer_output.csv"
    ))
    .unwrap();
    let got = text(
        st.rpc(
            "feat/grafo",
            &json!({"kind": "biot", "request": {"read": csv}}),
            &[],
        )
        .unwrap(),
    );
    assert_eq!(got, fx["read"]["list"].as_str().unwrap());
    let bad = st.rpc(
        "feat/grafo",
        &json!({"kind": "biot", "request": {"read": "a,b\n1,2\n"}}),
        &[],
    );
    assert_eq!(bad.err().map(|e| e.key), Some("error.biot.columns"));
}
