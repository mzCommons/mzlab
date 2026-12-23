//! `flow/import` of the app is `mzlab_feat::import::flow::route`, the body of the `import` `.wasm` export `flow_import`; its folder is what `flow/package` saves.
use mzlab_core::zip::pack;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_feat::import::flow::route;
use serde_json::{json, Value};

const QUANT: &str = "row ID,row m/z,row retention time,A.mzML Peak area,B.mzML Peak area\n4,210.5,1.5,100,0\n2,180.25,2.5,80,70\n";

fn ask(state: &State, op: &str, p: &Value, body: &[u8]) -> Vec<u8> {
    match state.rpc(op, p, body).unwrap() {
        Answer::Bytes(b) => b,
        Answer::Text(t) => panic!("text: {t}"),
    }
}

#[test]
fn the_app_gives_the_bytes_of_the_engine() {
    let state = State::new();
    let body = pack(&[("quant.csv", QUANT.as_bytes())]);
    let get = |op: &str| {
        let p = json!({"op": op, "polarity": "positive"});
        let got = ask(&state, "flow/import", &p, &body);
        assert_eq!(got, route(op, "positive", &body).unwrap());
        got
    };
    let report: Value = serde_json::from_slice(&get("report")).unwrap();
    assert_eq!(report["schema"], "flow-import/1");
    let package = ask(
        &state,
        "flow/package",
        &json!({"op": "save"}),
        &get("folder"),
    );
    let info = ask(&state, "flow/package", &json!({"op": "info"}), &package);
    let info: Value = serde_json::from_slice(&info).unwrap();
    assert_eq!(info["shown"], "attrib/import.json");
    let e = state.rpc("flow/import", &json!({"op": "report"}), &pack(&[]));
    assert_eq!(e.err().unwrap().key, "err.run.input");
}
