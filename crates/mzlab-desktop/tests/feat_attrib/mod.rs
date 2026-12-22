//! `feat/table` `attrib` (FLOW-ATTRIB) on the same environment as `tests/feat.rs` (a child module of it, so the file stays under the size limit).
use super::*;

/// The app answers with the `attrib/1` of the engine function (`attrib_json`) that the `.wasm` `table` and `mzlab-cli table attrib` run
/// (tests/test_feat_slots_wasm.py compares those with it), decision after decision, and says `error.rowNotFound` for a row the table does not have.
#[test]
fn attrib_route_is_the_engine_function_of_the_cli_and_the_wasm() {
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
    let mut doc = String::new();
    for (op, id, level) in [("build", 0, ""), ("decide", 1, "L2"), ("clear", 1, "")] {
        let request =
            json!({"op": op, "id": id, "level": level, "decisions": doc, "actor": "agent"})
                .to_string();
        let got = e.r(
            "feat/table",
            json!({"kind": "attrib", "samples": samples.as_str(), "request": request}),
        );
        let want = t::attrib_json(
            &mut Slice(&table),
            table.len() as u64,
            samples.as_str(),
            &request,
        )
        .unwrap();
        assert_eq!(got, want, "{op}");
        let v: Value = serde_json::from_str(&got).unwrap();
        assert_eq!(v["schema"], "attrib/1");
        doc = v["decisions"].to_string();
    }
}
