//! `frag-atoms/1` on small public molecules; the m/z are computed here from the formula of each piece.
use super::frag_atoms_json;
use mzlab_core::elements::{mass, parse_formula as parse, PROTON};
use serde_json::{json, Value};

fn ion(f: &str) -> f64 {
    mass(&parse(f).unwrap()) + PROTON
}

fn ask(smiles: &str, peaks: &[(f64, &str)]) -> Value {
    let peaks: Vec<Value> = peaks
        .iter()
        .map(|(mz, k)| json!({"mz": mz, "kind": k}))
        .collect();
    let req = json!({"smiles": smiles, "polarity": 1, "peaks": peaks});
    serde_json::from_str(&frag_atoms_json(&req.to_string()).unwrap()).unwrap()
}

// N-benzylacetamide: CC(=O)NCc1ccccc1, atoms 0-3 the acetamide, 4 the CH2, 5-10 the ring.
const BENZYL: &str = "CC(=O)NCc1ccccc1";

#[test]
fn a_piece_names_its_atoms_and_the_cut_bond() {
    let j = ask(BENZYL, &[(ion("C2H5NO"), "direct")]);
    let e = &j["peaks"][0]["explanations"][0];
    assert_eq!(e["atoms"], json!([0, 1, 2, 3]));
    assert_eq!(e["bond"], json!([3, 4]));
    assert_eq!(e["variant"], "ion");
    assert!(j["regions"].is_null() && j["warnings"] == json!([]));
}

#[test]
fn every_explanation_of_a_symmetric_molecule_is_listed() {
    // dibenzylamine: each benzylamine side gives the same ion
    let j = ask("c1ccccc1CNCc1ccccc1", &[(ion("C7H9N"), "direct")]);
    let e = j["peaks"][0]["explanations"].as_array().unwrap();
    assert_eq!(e.len(), 2, "{e:?}");
    assert_ne!(e[0]["atoms"], e[1]["atoms"]);
}

#[test]
fn the_uncut_molecule_and_a_peak_without_explanation() {
    let j = ask(BENZYL, &[(ion("C9H11NO"), "direct"), (57.1234, "direct")]);
    let e = &j["peaks"][0]["explanations"][0];
    assert!(e["bond"].is_null());
    assert_eq!(e["atoms"].as_array().unwrap().len(), 11);
    assert_eq!(j["peaks"][1]["explanations"], json!([]));
}

#[test]
fn direct_and_shifted_peaks_split_the_atoms() {
    // the acetamide piece is unchanged, the benzylamine piece carries the shift
    let j = ask(
        BENZYL,
        &[(ion("C2H5NO"), "direct"), (ion("C7H9N"), "shifted")],
    );
    assert_eq!(j["regions"]["kept"], json!([0, 1, 2, 3]));
    assert_eq!(j["regions"]["changed"], json!([4, 5, 6, 7, 8, 9, 10]));
    assert_eq!(j["regions"]["undecided"], json!([]));
}

#[test]
fn a_loss_or_the_whole_molecule_decides_nothing() {
    let water = ion("C9H11NO") - mass(&parse("H2O").unwrap());
    let j = ask(BENZYL, &[(water, "direct"), (ion("C9H11NO"), "shifted")]);
    assert!(!j["peaks"][0]["explanations"].as_array().unwrap().is_empty());
    assert_eq!(j["regions"]["kept"], json!([]));
    assert_eq!(j["regions"]["changed"], json!([]));
    assert_eq!(j["regions"]["undecided"].as_array().unwrap().len(), 11);
}

#[test]
fn contradicting_peaks_say_so() {
    let same = ion("C2H5NO");
    let j = ask(BENZYL, &[(same, "direct"), (same, "shifted")]);
    assert_eq!(j["warnings"], json!(["conflict"]));
    assert_eq!(j["regions"]["changed"], json!([]));
}

#[test]
fn salts_and_charged_structures_give_a_reason() {
    for (smiles, why) in [("CC(=O)O.CCN", "mixture"), ("C[N+](C)(C)C", "charged")] {
        let j = ask(smiles, &[(60.0, "direct")]);
        assert_eq!(j["warnings"], json!([why]), "{smiles}");
        assert_eq!(j["peaks"][0]["explanations"], json!([]));
    }
    // a nitro group is written with charges and is neutral
    let j = ask("Cc1ccccc1[N+](=O)[O-]", &[(60.0, "direct")]);
    assert_eq!(j["warnings"], json!([]));
}

#[test]
fn negative_ions_and_refused_requests() {
    let mz = mass(&parse("C2H5NO").unwrap()) - PROTON;
    let req = json!({"smiles": BENZYL, "polarity": -1, "peaks": [{"mz": mz}]}).to_string();
    let j: Value = serde_json::from_str(&frag_atoms_json(&req).unwrap()).unwrap();
    assert_eq!(
        j["peaks"][0]["explanations"][0]["atoms"],
        json!([0, 1, 2, 3])
    );
    for r in [
        json!({}),
        json!({"smiles": "CC", "polarity": 1}),
        json!({"smiles": "CC", "polarity": 1, "peaks": []}),
        json!({"smiles": "CC", "polarity": 0, "peaks": [{"mz": 50}]}),
        json!({"smiles": "CC", "polarity": 1, "ppm": 0, "peaks": [{"mz": 50}]}),
        json!({"smiles": "CC", "polarity": 1, "peaks": [{"mz": -1}]}),
        json!({"smiles": "CC", "polarity": 1, "peaks": [{"mz": 50, "kind": "x"}]}),
    ] {
        let e = frag_atoms_json(&r.to_string()).unwrap_err();
        assert_eq!(e.key, "error.fragAtoms.request", "{r}");
    }
    let r = json!({"smiles": "not a smiles", "polarity": 1, "peaks": [{"mz": 50}]});
    assert!(frag_atoms_json(&r.to_string()).is_err());
}
