//! Glycan compositions (`api/glycan`, op `lr_glycan`, `glycan/1`) in the app and in the site: the same bodies go to the app and to the core function the CLI
//! uses and the answers must be the same bytes; the lazy `.wasm` of the site is held to the same fixture by `tests/test_glycan_wasm.py`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

/// Requests with calculated peaks of Hex2NeuAc1 (B ions, marker ions and one unrelated peak), every option once, and failures.
fn bodies() -> Vec<String> {
    let peaks = json!([
        [274.0921, 100.0],
        [292.1027, 60.0],
        [454.1555, 40.0],
        [163.0601, 30.0],
        [200.2, 12.0],
        [90.1, 0.5]
    ]);
    let with = |extra: Value| {
        let mut r = json!({"mz": 634.2189, "peaks": peaks});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        r.to_string()
    };
    vec![
        with(json!({})),
        with(json!({"adducts": ["[M+H]+", "[M+Na]+", "[M+NH4]+"], "tol": 20, "max": 3, "tag": {"scan": 7}})),
        with(json!({"ms2_tol": 300, "ms2_unit": "mda"})),
        with(json!({"residues": "Hex:0-3,NeuAc:0-1", "tol": 4, "unit": "mda", "minrel": 0})),
        json!({"mz": 634.2189}).to_string(),
        json!({"mz": 1761.6683, "end": "2-AB", "adducts": ["[M+H]+"]}).to_string(),
        json!({"mz": 1112.3988, "adducts": ["[M+2H]2+", "[M+H+Na]2+", "[M+2Na]2+"], "tol": 50}).to_string(),
        json!({"mz": 868.418, "adducts": ["[M+Na]+"], "deriv": "permethylated", "peaks": [[376.1966, 5.0], [344.1704, 9.0]]}).to_string(),
        json!({"mz": 259.0129, "adducts": ["[M-H]-"], "residues": "Hex:0-2,Sulf:0-1,Phos:0-1", "tol": 60, "peaks": [[96.9601, 10.0], [79.9574, 4.0]]}).to_string(),
        json!({"mz": 301.2162}).to_string(),
        with(json!({"residues": "Hex:3-1"})),
        with(json!({"deriv": "permethylated", "end": "PA"})),
        with(json!({"adducts": ["[2M+H]+"]})),
        "not json".into(),
    ]
}

#[test]
fn the_app_answers_the_core_bytes_for_every_body() {
    let s = State::new();
    for b in bodies() {
        let want = mzlab_core::glycan::route(&b).map_err(|e| e.key.to_string());
        let got = match s.rpc("lr_glycan", &json!({"body": b}), &[]) {
            Ok(Answer::Text(t)) => Ok(t),
            Ok(Answer::Bytes(_)) => panic!("bytes"),
            Err(e) => Err(e.key.to_string()),
        };
        assert_eq!(got, want, "{b}");
    }
}

/// The fixture the lazy `.wasm` is held to: every request with the answer of the core. `MZLAB_BLESS_GLYCAN=1` rewrites it after an intended change.
#[test]
fn the_fixture_holds_the_answer_of_the_core_for_every_body() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/glycan/answers.json");
    let cases: Vec<Value> = bodies()
        .iter()
        .map(|b| {
            let a = mzlab_core::glycan::route(b).map_err(|e| e.to_json());
            json!({"request": b, "answer": a.clone().ok(), "error": a.err()})
        })
        .collect();
    let doc = json!({"cases": cases});
    if std::env::var_os("MZLAB_BLESS_GLYCAN").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    }
    let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        have, doc,
        "run with MZLAB_BLESS_GLYCAN=1 after an intended change"
    );
}
