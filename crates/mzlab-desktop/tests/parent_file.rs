//! The file control of the Flow parent card in the app: `feat/grafo` kind `open` of the file bytes (base64), then kind `parent` of the molfile
//! text, gives the `parent/1` bytes of every case of `tests/dati/parent_file.json` (an SDF of two records, a UTF-16 molfile). The same fixture is
//! checked against the molkit `.wasm` and `mzlab-cli mol parent FILE` in tests/test_parent_file_wasm.py.

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

fn text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

#[test]
fn open_then_parent_gives_the_bytes_of_the_file_fixture() {
    let fx: Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_file.json")).unwrap();
    let st = State::new();
    for c in fx["cases"].as_array().unwrap() {
        let open = json!({"kind": "open", "request": {"data": c["bytes_b64"]}});
        let opened: Value =
            serde_json::from_str(&text(st.rpc("feat/grafo", &open, &[]).unwrap())).unwrap();
        let spec = format!("molfile:{}", opened["text"].as_str().unwrap());
        let p = json!({"kind": "parent", "request": {"spec": spec}});
        assert_eq!(
            text(st.rpc("feat/grafo", &p, &[]).unwrap()),
            c["parent"].as_str().unwrap(),
            "{}",
            c["name"]
        );
    }
}

#[test]
fn a_stored_card_made_again_gives_the_bytes_of_the_kept_fixture() {
    // the Flow card on an ion or time change: kind `parent` of {"card": stored card, settings} (tests/dati/parent_kept.json)
    let fx: Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_kept.json")).unwrap();
    let st = State::new();
    for c in fx["cases"].as_array().unwrap() {
        let mut r = c["settings"].clone();
        r["card"] = serde_json::from_str(c["card"].as_str().unwrap()).unwrap();
        let p = json!({"kind": "parent", "request": r});
        assert_eq!(
            text(st.rpc("feat/grafo", &p, &[]).unwrap()),
            c["parent"].as_str().unwrap(),
            "{}",
            c["name"]
        );
    }
}
