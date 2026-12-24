//! `flow/package` of the app is `mzlab_ops::flowpkg::native`: `route` (the body of the `flowpkg` `.wasm` export `flow_package`: package, members and long CSV)
//! and `save` (the run folder, with the attribution table of the engine).
use mzlab_core::zip::pack;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_ops::flowpkg::{native, route};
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
    // the run folder: a table that is not one stops at the attribution, with the error of the engine
    let folder = |files: &[(&str, &[u8])]| (json!({"op": "save"}), pack(files));
    let (op, run) = folder(&[
        ("plan.json", PLAN.as_bytes()),
        ("prov.json", prov.as_bytes()),
        ("report.json", br#"{"schema":"run-report/2"}"#),
    ]);
    let refused = |r: Option<mzlab_core::error::Error>| r.unwrap().key;
    let ours = refused(state.rpc("flow/package", &op, &run).err());
    assert_eq!(ours, refused(native("save", "{}", &run).err()));
    let e = state
        .rpc("flow/package", &json!({"op": "read"}), b"x")
        .err()
        .unwrap();
    assert_eq!(e.key, "err.pack.flowRead");
}

/// The page of the app sends the packed files as the body of the POST, because `rpc` reads its whole body as JSON (`flow-button-package.js`, `F.desktopRaw`):
/// the routes `flow/package`, `flow/library-needs` and `flow/library-revision` of `protocol.rs` must answer the bytes of the engine, and nothing else.
#[test]
fn the_routes_that_take_the_body_of_the_post_answer_the_bytes_of_the_engine() {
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
    let got = |route: &str, query: &str, body: &[u8]| {
        let r = mzlab_desktop::protocol::handle_body(&state, route, query, body);
        assert_eq!(r.status, 200, "{route}?{query}");
        r.body
    };
    assert_eq!(got("flow/package", "op=write", &members), zip);
    assert_eq!(
        got("flow/package", "op=read", &zip),
        route("read", "{}", &zip).unwrap()
    );
    let have = format!(
        "op=info&params={}",
        r#"{"have":["aa"]}"#.replace('"', "%22")
    );
    assert_eq!(
        got("flow/package", &have, &zip),
        route("info", r#"{"have":["aa"]}"#, &zip).unwrap()
    );
    // the packed run, not the package: `needs/1` reads prov.json and the files of the run
    let wanted = mzlab_feat::flow_reports::search::needs_packed(&members).unwrap();
    assert_eq!(got("flow/library-needs", "", &members), wanted.into_bytes());
    // the inclusion list of one reviewed action of the follow-up report: the payload is the body, `id` names the action
    let payload = r#"{"ranked":[{"id":"ms2 a","action":"ms2","targets":[{"row_uid":"r1","mz":200.1,"charge":1,"start_min":4.5,"end_min":5.5}],"new_questions":[{"row_uid":"r1","question":"which isomer"}]}]}"#;
    assert_eq!(
        got("flow/report-inclusion", "id=ms2%20a", payload.as_bytes()),
        mzlab_feat::flow_reports::inclusion(payload, "ms2 a")
            .unwrap()
            .into_bytes()
    );
    let unknown = mzlab_desktop::protocol::handle_body(
        &state,
        "flow/report-inclusion",
        "id=none",
        payload.as_bytes(),
    );
    assert_eq!(unknown.status, 400);
    assert!(String::from_utf8_lossy(&unknown.body).contains("err.flow.followUp.action"));

    // a table of another program: the report and the run folder of the engine
    let table = pack(&[(
        "invented.mztab",
        include_bytes!("../../../tests/data/untargeted/mztab/invented.mztab"),
    )]);
    for op in ["report", "folder"] {
        assert_eq!(
            got("flow/import", &format!("op={op}&polarity="), &table),
            mzlab_feat::import::flow::route(op, "", &table).unwrap()
        );
    }
    // a body that is not a package: the key of the engine, never an empty answer
    let bad = mzlab_desktop::protocol::handle_body(&state, "flow/package", "op=read", b"x");
    assert_eq!(bad.status, 400);
    assert!(String::from_utf8_lossy(&bad.body).contains("err.pack.flowRead"));
}
