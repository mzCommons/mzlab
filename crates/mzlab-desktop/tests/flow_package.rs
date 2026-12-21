//! `flow/package` of the app is `mzlab_ops::flowpkg::route` (the body of the `flowpkg` `.wasm` export `flow_package`): package, members and long CSV.
use mzlab_ops::flowpkg::route;
use mzlab_core::zip::pack;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[],"steps":[]}"#;
const ATTRIB: &str = r#"{"schema":"attrib/1","files":[{"file":"a.mzML","file_uid":"f1"}],"rows":[{"id":1,"row_uid":"r1","name":"Unknown","mz":200.1,"rt":5}],
"measures":[{"id":1,"cells":[{"state":"detected","area":0}]}],"keys":{"rows":[{"id":1,"row_uid":"r1"}]},"decisions":{"decisions":[]}}"#;

fn ask(state: &State, p: &Value, body: &[u8]) -> Vec<u8> {
    match state.rpc("flow/package", p, body).unwrap() {
        Answer::Bytes(b) => b,
        Answer::Text(t) => panic!("text: {t}"),
    }
}

#[test]
fn the_app_gives_the_bytes_of_the_engine() {
    let state = State::new();
    let sha = mzlab_core::budget::sha256_hex(PLAN.as_bytes());
    let prov = format!(
        r#"{{"schema":"prov/1","plan_sha256":"{sha}","entity":{{"file:a.mzML":{{"sha256":"aa","type":"mzml"}}}}}}"#
    );
    let members = pack(&[
        ("plan.json", PLAN.as_bytes()),
        ("prov.json", prov.as_bytes()),
        ("tables/ali.mzfeat", &[0, 255, 1]),
        ("attrib/ali.json", ATTRIB.as_bytes()),
    ]);
    let zip = ask(&state, &json!({"op": "write"}), &members);
    assert_eq!(zip, route("write", "{}", &members).unwrap());
    assert_eq!(
        ask(&state, &json!({"op": "read"}), &zip),
        route("read", "{}", &zip).unwrap()
    );
    let info = ask(&state, &json!({"op": "info", "have": ["aa"]}), &zip);
    assert_eq!(info, route("info", r#"{"have":["aa"]}"#, &zip).unwrap());
    let long = json!({"op": "long", "kind": "cells", "tab": true});
    assert_eq!(
        ask(&state, &long, ATTRIB.as_bytes()),
        route("long", &long.to_string(), ATTRIB.as_bytes()).unwrap()
    );
    let e = state
        .rpc("flow/package", &json!({"op": "read"}), b"x")
        .err()
        .unwrap();
    assert_eq!(e.key, "err.pack.flowRead");
}
