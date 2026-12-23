//! `feat/table` `tags` (ROW-TAGS) and `mobility` (IMS-CCS-FEATURE) on the same environment as `tests/feat.rs` (a child module of it, so the file stays under the size limit).
use super::*;

/// `feat/table` `tags` (ROW-TAGS): the app answers with the `tags/1` of the engine function (`tags_json`) that the `.wasm` `slots` and `mzlab-cli table tag` run
/// (tests/test_feat_slots_wasm.py compares those with it), edit after edit, and says `error.rowNotFound` for a row the table does not have.
#[test]
fn tags_route_is_the_engine_function_of_the_cli_and_the_wasm() {
    use mzlab_ops::run::table::core as t;
    let e = setup();
    let (_, table) = detect_and_align(&e);
    let list: Vec<Value> = NAMES
        .iter()
        .map(|n| json!({"name": n, "sha256": ""}))
        .collect();
    let samples = e.r(
        "feat/table",
        json!({"kind": "samples", "files": json!({"files": list}).to_string()}),
    );
    let view = e.json(
        "feat/table",
        json!({"kind": "view", "samples": samples.as_str(), "spec": ""}),
    );
    let id = view["rows"][0].as_u64().unwrap();
    let mut doc = String::new();
    for (op, word) in [
        ("add", "check"),
        ("add", "TP?"),
        ("remove", "check"),
        ("undo", ""),
    ] {
        let request =
            json!({"doc": doc, "op": op, "id": id, "word": word, "actor": "agent"}).to_string();
        let got = e.r(
            "feat/table",
            json!({"kind": "tags", "samples": samples.as_str(), "request": request}),
        );
        let want = t::tags_json(
            &mut Slice(&table),
            table.len() as u64,
            samples.as_str(),
            &request,
        )
        .unwrap();
        assert_eq!(got, want, "{op} {word}");
        doc = got;
    }
    let d: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(d["tags"], json!({ id.to_string(): ["TP?", "check"] }));
    assert_eq!(d["log"].as_array().unwrap().len(), 2);
}

/// `feat/table` `mobility`: the ions asked of the files and the `row-mobility/1` of their answers are those of the engine function that the `.wasm` `table` and
/// `mzlab-cli table mobility` run; the view with the document has its columns.
#[test]
fn mobility_route_is_the_engine_function_of_the_cli_and_the_wasm() {
    use mzlab_ops::run::table::core as t;
    let e = setup();
    let (_, table) = detect_and_align(&e);
    let list: Vec<Value> = NAMES
        .iter()
        .map(|n| json!({"name": n, "sha256": ""}))
        .collect();
    let samples = e.r(
        "feat/table",
        json!({"kind": "samples", "files": json!({"files": list}).to_string()}),
    );
    let ask = |request: Value| {
        let request = request.to_string();
        let got = e.r(
            "feat/table",
            json!({"kind": "mobility", "samples": samples.as_str(), "request": request}),
        );
        let size = table.len() as u64;
        let want = t::mobility_json(&mut Slice(&table), size, samples.as_str(), &request).unwrap();
        assert_eq!(got, want);
        serde_json::from_str::<Value>(&got).unwrap()
    };
    let asked = ask(json!({"op": "ask", "z": 1}));
    let first = &asked["files"][0];
    let id = first["ions"][0][0].clone();
    let answer = json!({"schema": "mobility-rows/1", "unit": "k0", "ppm": 20, "gas": 28.0134, "temp": 305, "rows": [[id, 1.1, 0.02, 250.5]]});
    let doc = ask(
        json!({"op": "join", "z": 1, "answers": [{"file": first["file"], "answer": answer.to_string()}]}),
    );
    assert_eq!(doc["rows"][id.to_string()]["ccs"], 250.5);
}
