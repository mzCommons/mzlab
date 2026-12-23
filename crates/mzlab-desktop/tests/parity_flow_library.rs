//! `flow/library-revision` of the app gives the text of the engine the `.wasm` calls, and `flow report --lib` of the CLI gives the same document (see its own tests).
use mzlab_core::budget::sha256_hex;
use mzlab_core::zip::pack;
use mzlab_desktop::{rpc::Answer, State};
use mzlab_feat::flow_reports::search::revise_packed;
use mzlab_lib::flowmatch::{match_text_set, MatchJob};
use serde_json::{json, Value};

fn spectrum(field: &str, name: &str) -> String {
    format!("BEGIN IONS\n{field}={name}\nPEPMASS=300.1\nCHARGE=1+\nIONMODE=Positive\n50.5 100\n80.5 60\nEND IONS\n")
}

#[test]
fn the_route_gives_the_text_of_the_engine() {
    let query = spectrum("ACCESSION", "1");
    let old = spectrum("NAME", "Alpha");
    let new = old.clone() + &spectrum("NAME", "Twin");
    let job = MatchJob {
        step: "table.match",
        algorithm: None,
        params: &[("top_n".to_string(), mzlab_core::json::Value::Num(5.0))],
    };
    let hits = match_text_set(
        &job,
        ("rows.mgf", query.as_bytes()),
        &[("lib.mgf", old.as_bytes())],
    )
    .unwrap();
    let entity = |ty: &str, text: &str| json!({"type":ty,"sha256":sha256_hex(text.as_bytes()),"bytes":text.len(),"label":"x"});
    let prov = json!({"schema":"prov/1","agent":{"name":"mzLab","version":env!("CARGO_PKG_VERSION")},
        "entity":{"file:lib.mgf":entity("library", &old),"tm.hits":entity("candidates", &hits)},
        "activity":{"tm":{"step":"table.match@1","params":{"top_n":5},"used":["file:lib.mgf"],"generated":["tm.hits"]}}})
    .to_string();
    let attrib =
        json!({"schema":"attrib/1","rows":[{"id":1,"row_uid":"u","evidence":"e"}]}).to_string();
    let body = pack(&[
        ("prov.json", prov.as_bytes()),
        ("attrib.json", attrib.as_bytes()),
        ("run/tm.json", hits.as_bytes()),
        ("rows.mgf", query.as_bytes()),
        ("new/new.mgf", new.as_bytes()),
    ]);

    let state = State::new();
    let Answer::Text(text) = state
        .rpc("flow/library-revision", &json!({}), &body)
        .unwrap()
    else {
        panic!("expected a document");
    };
    assert_eq!(text, revise_packed(&body).unwrap());
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["search"]["baseline"], "archived");
    assert_eq!(doc["rows"][0]["comparison"]["newly_ambiguous"], true);
    assert!(state
        .rpc("flow/library-revision", &json!({}), b"bad")
        .is_err());
}
