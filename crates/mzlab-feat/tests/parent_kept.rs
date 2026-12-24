//! A stored `parent/1` made again with new settings (request key `card`, the Flow card on an ion or time change): the bytes of
//! `tests/dati/parent_kept.json` (also held against `mzlab-cli mol parent --card`, the app and the molkit `.wasm`), the source notes and
//! the pKa atom numbers of the file kept, and the keyed errors of a bad card. Needs the feature `check` (`chem::parent_card`).
#![cfg(feature = "check")]

use mzlab_feat::chem::parent_card::parent_json;
use serde_json::{json, Value};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/dati/parent_kept.json")).unwrap()
}

/// The engine request of a case: the stored card and the settings.
fn request(c: &Value) -> Value {
    let mut r = c["settings"].clone();
    r["card"] = serde_json::from_str(c["card"].as_str().unwrap()).unwrap();
    r
}

#[test]
fn every_case_gives_the_bytes_of_the_fixture() {
    for c in fixture()["cases"].as_array().unwrap() {
        let got = parent_json(&request(c).to_string()).unwrap();
        assert_eq!(got, c["parent"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn the_source_notes_survive_and_the_settings_are_the_new_ones() {
    let fx = fixture();
    let case = |n: &str| -> Value {
        let c = fx["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == n)
            .unwrap();
        serde_json::from_str(c["parent"].as_str().unwrap()).unwrap()
    };
    let p = case("sdf_records_ion_rt");
    assert_eq!(p["input"], json!({"kind": "molfile", "spec": "molfile"}));
    assert_eq!(
        (p["adduct"].as_str(), p["rt"].as_f64()),
        (Some("[M-H]-"), Some(4.2))
    );
    assert_eq!(p["warnings"][0]["key"], "records");
    assert!(p["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["key"] == "molfile_version"));
    assert!(p["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["value"] == "[M-H]- (given)"));
    assert_eq!(case("utf16_title_ion")["name"], "parent P");
    // the acid O is atom 1 of the file and atom 2 of the SMILES: the card keeps the file's number
    assert_eq!(
        case("reordered_atoms")["predicted"]["pka"]["groups"][0]["atom"],
        1
    );
    let edited = case("predictions_differ");
    assert_eq!(edited["predicted"]["pka"]["groups"][0]["atom"], 2);
    assert!(edited["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["key"] == "card"));
}

#[test]
fn a_card_made_again_with_its_own_settings_is_the_same_card() {
    let fx: Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_file.json")).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let stored: Value = serde_json::from_str(c["parent"].as_str().unwrap()).unwrap();
        let got = parent_json(&json!({ "card": stored }).to_string()).unwrap();
        assert_eq!(got, c["parent"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn a_bad_card_is_a_request_error() {
    let ok: Value = serde_json::from_str(fixture()["cases"][0]["card"].as_str().unwrap()).unwrap();
    let key = |r: Value| parent_json(&r.to_string()).unwrap_err().key;
    assert_eq!(
        key(json!({"card": ok, "spec": "smiles:CCO"})),
        "err.parent.request"
    );
    assert_eq!(key(json!({"card": ok, "db": "x"})), "err.parent.request");
    let edit = |k: &str, v: Value| {
        let mut c = ok.clone();
        c[k] = v;
        key(json!({ "card": c }))
    };
    assert_eq!(edit("schema", json!("parent/0")), "err.parent.request");
    assert_eq!(edit("smiles", Value::Null), "err.parent.request");
    assert_eq!(
        edit("input", json!({"kind": "molfile"})),
        "err.parent.request"
    );
    assert_eq!(edit("warnings", json!([{"key": 1}])), "err.parent.request");
    assert_eq!(edit("smiles", json!("C((")), "err.mol.draw.smiles");
    // a card with null is a request with no card
    assert_eq!(key(json!({"card": null})), "err.parent.request");
}
