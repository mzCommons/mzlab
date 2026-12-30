//! The peptide calculation (`api/peptide`, op `lr_peptide`, `peptide/1`) in the app: the same bodies go to the app and to the core function the CLI uses, and the
//! answers must be the same bytes. The `.wasm` of the site is held to the same fixture by `tests/test_peptide_wasm.py`.
#[path = "shared/on_app.rs"]
mod on_app;

use mzlab_desktop::State;
use on_app::on_app;
use serde_json::{json, Value};
use std::path::Path;

/// Invented peptides: every kind of place, each way of breaking, the CSV and the refusals.
fn bodies() -> Vec<String> {
    let all = [
        json!({"seq": "SAGTEK"}),
        json!({"seq": "SAGTEK/3", "frag": "all", "loss": "1"}),
        json!({"seq": "[Acetyl]-SAGM[Oxidation]T[Phospho]EK", "z": "2", "frag": "ethcd", "loss": 1}),
        json!({"seq": "[Phospho]?SAGTEYK", "z": 3, "fz": 2}),
        json!({"seq": "[Phospho]?SAGTEYK", "z": 3, "format": "csv"}),
        json!({"seq": "<[Carbamidomethyl]@C>AC(?DG)BK[Label:13C(6)15N(2)]", "frag": "etd"}),
        json!({"seq": "<15N>{Hex}SAX[+99.5]K-[Amidated]", "frag": "b,y"}),
        json!({"seq": "GUAGAK", "iso": 5}),
        json!({"seq": ""}),
        json!({"seq": "SAG[Nosuch]K"}),
        json!({"seq": "SAGK/-1"}),
        json!({"seq": "SAGK", "frag": "q"}),
        json!({"seq": "SAGK", "z": 0}),
    ];
    let mut v: Vec<String> = all.iter().map(Value::to_string).collect();
    v.push("not json".into());
    v
}

fn core(body: &str) -> mzlab_core::error::Result<String> {
    mzlab_core::peptide::route::route_body(body)
}

#[test]
fn the_app_gives_the_answer_of_the_core_and_the_same_error_keys() {
    let st = State::new();
    for body in bodies() {
        let want = core(&body).map_err(|e| e.key.to_string());
        assert_eq!(on_app(&st, "lr_peptide", &body), want, "{body}");
    }
}

/// `MZLAB_BLESS_PEPTIDE=1` rewrites the fixture after an intended change.
#[test]
fn the_fixture_holds_the_answer_of_the_core_for_every_body() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/peptide/route.json");
    let cases: Vec<Value> = bodies()
        .iter()
        .map(|b| {
            let a = core(b).map_err(|e| e.to_json());
            json!({"request": b, "answer": a.clone().ok(), "error": a.err()})
        })
        .collect();
    let doc = json!({"cases": cases});
    if std::env::var_os("MZLAB_BLESS_PEPTIDE").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    }
    let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        have, doc,
        "run with MZLAB_BLESS_PEPTIDE=1 after an intended change"
    );
}
