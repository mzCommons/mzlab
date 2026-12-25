//! `feat/grafo` kinds `structure_task` and `structure_proposals`: the assistant's structure task of one synthetic feature card and the checked answer are
//! the bytes of `tests/dati/structure_proposal.json`, which tests/test_molkit_wasm.py checks against the molkit `.wasm` and `mzlab-cli llm context`,
//! whether the request comes as an object (re-serialised with sorted keys) or as text.

#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::State;
use serde_json::json;

#[test]
fn structure_routes_give_the_bytes_of_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/structure_proposal.json")).unwrap();
    let st = State::new();
    for (kind, req, want) in [
        ("structure_task", "task_request", "task"),
        ("structure_proposals", "answer_request", "proposals"),
    ] {
        let want = fx[want].as_str().unwrap();
        let as_object = json!({"kind": kind, "request": fx[req].clone()});
        let as_text = json!({"kind": kind, "request": fx[req].to_string()});
        assert_eq!(
            text(st.rpc("feat/grafo", &as_object, &[]).unwrap()),
            want,
            "{kind}"
        );
        assert_eq!(
            text(st.rpc("feat/grafo", &as_text, &[]).unwrap()),
            want,
            "{kind}"
        );
    }
    let bad = st.rpc(
        "feat/grafo",
        &json!({"kind": "structure_task", "request": {"docs": {"schema": "row/2"}}}),
        &[],
    );
    assert_eq!(bad.err().map(|e| e.key), Some("err.llm.structure.task"));
}
