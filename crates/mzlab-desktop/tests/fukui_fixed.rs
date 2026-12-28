//! The route `feat/grafo` with `kind: "fukui_fixed"` gives the same `fukui-fixed/1` as `mzlab_chem::fixed::fukui_fixed_json` (the function of the `.wasm`
//! `chem`, `fukui_fixed`), and keeps the key of an error. Invented water geometry (angstrom).

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

const EL: [u8; 3] = [8, 1, 1];
const XYZ: [[f64; 3]; 3] = [
    [0.0, 0.0, 0.119262],
    [0.0, 0.763239, -0.477047],
    [0.0, -0.763239, -0.477047],
];

#[test]
fn fukui_fixed_route_equals_the_function() {
    let st = State::new();
    let direct = mzlab_chem::fixed::fukui_fixed_json(&EL, &XYZ, false).unwrap();
    let flat: Vec<f64> = XYZ.iter().flatten().copied().collect();
    let req = json!({"kind": "fukui_fixed", "el": EL, "xyz": flat, "water": false});
    match st.rpc("feat/grafo", &req, &[]).unwrap() {
        Answer::Text(t) => assert_eq!(t, direct),
        Answer::Bytes(_) => panic!("bytes"),
    }
    let bad = json!({"kind": "fukui_fixed", "el": EL, "xyz": [0.0, 0.0], "water": false});
    assert_eq!(
        st.rpc("feat/grafo", &bad, &[]).err().map(|e| e.key),
        Some("error.chem.opts")
    );
}

/// The route with `kind: "fukui_gate"` gives the `fukui-gate/1` of the shared fixture (`tests/dati/fukui_gate.json`, also read by the molkit `.wasm` test)
/// and the key of a refusal.
#[test]
fn fukui_gate_route_equals_the_fixture() {
    let st = State::new();
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_gate.json")).unwrap();
    let req = json!({"kind": "fukui_gate", "request": fx["request"]});
    match st.rpc("feat/grafo", &req, &[]).unwrap() {
        Answer::Text(t) => assert_eq!(t, fx["gate"].as_str().unwrap()),
        Answer::Bytes(_) => panic!("bytes"),
    }
    let flat = json!({"kind": "fukui_gate", "request": {"molfile": fx["flat_molfile"]}});
    assert_eq!(
        st.rpc("feat/grafo", &flat, &[]).err().map(|e| e.key),
        Some("error.fukui.notThreeD")
    );
}

/// `{"drawn"}` and then `kind: "fukui_view"`: the two answers of the fixture that the engine, the CLI and the `.wasm` tests read too.
#[test]
fn fukui_view_route_equals_the_fixture() {
    let st = State::new();
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_view.json")).unwrap();
    let ask = |kind: &str, request: serde_json::Value| match st
        .rpc(
            "feat/grafo",
            &json!({"kind": kind, "request": request}),
            &[],
        )
        .unwrap()
    {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    let drawn = ask("fukui_gate", json!({"drawn": fx["molfile"]}));
    assert_eq!(drawn, fx["drawn"].as_str().unwrap());
    let view = ask("fukui_view", serde_json::from_str(&drawn).unwrap());
    assert_eq!(view, fx["view"].as_str().unwrap());
    for text in [
        include_str!("../../../tests/dati/fukui_view_butyne.json"),
        include_str!("../../../tests/dati/fukui_view_volume.json"),
    ] {
        let fx: serde_json::Value = serde_json::from_str(text).unwrap();
        let request = serde_json::from_str(fx["drawn"].as_str().unwrap()).unwrap();
        assert_eq!(ask("fukui_view", request), fx["view"].as_str().unwrap());
    }
}
