//! `parent/1` (`chem::parent_card`, the one function of the Flow input, the molkit `.wasm`, the app and `mzlab-cli mol parent`): the bytes of
//! `tests/dati/parent_card.json` (read by the CLI, desktop and molkit parity tests too), values checked by hand, the old parent-file reader on the card,
//! and keyed errors.

use mzlab_feat::chem::parent_card::parent_json;
use serde_json::{json, Value};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/dati/parent_card.json")).unwrap()
}

fn card(request: Value) -> Value {
    serde_json::from_str(&parent_json(&request.to_string()).unwrap()).unwrap()
}

#[test]
fn every_case_gives_the_bytes_of_the_fixture() {
    for c in fixture()["cases"].as_array().unwrap() {
        let got = parent_json(&c["request"].to_string()).unwrap();
        assert_eq!(got, c["parent"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn formula_mass_adducts_and_isotopes_are_the_hand_values() {
    let p = card(json!({"spec": "smiles:O=C(O)c1ccccc1Cl"}));
    assert_eq!(p["formula"], "C7H5ClO2");
    assert!((p["mass"].as_f64().unwrap() - 155.997807).abs() < 1e-6);
    let mz = |pol: &str, a: &str| -> f64 {
        p["adducts"][pol]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["adduct"] == a)
            .unwrap()["mz"]
            .as_f64()
            .unwrap()
    };
    assert!((mz("positive", "[M+H]+") - 157.0051).abs() < 1e-4);
    assert!((mz("negative", "[M-H]-") - 154.9905).abs() < 1e-4);
    // one chlorine: M+2 is about a third of M
    let m2 = p["isotopes"][0]["peaks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["off"] == 2)
        .unwrap()["pct"]
        .as_f64()
        .unwrap();
    assert!((m2 - 32.7).abs() < 0.5, "{m2}");
    assert_eq!(p["isotopes"][0]["adduct"], "[M+H]+");
    assert_eq!(p["isotopes"][1]["adduct"], "[M-H]-");
}

#[test]
fn a_molecule_without_hydrogen_or_with_a_rare_element_gets_its_card() {
    let names = |p: &Value, pol: &str| -> Vec<String> {
        p["adducts"][pol]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["adduct"].as_str().unwrap().to_string())
            .collect()
    };
    // hexachlorobenzene has no H to lose: no [M-H]-, and the negative pattern is that of the first adduct it can form
    let p = card(json!({"spec": "smiles:Clc1c(Cl)c(Cl)c(Cl)c(Cl)c1Cl"}));
    assert_eq!(p["formula"], "C6Cl6");
    assert_eq!(
        names(&p, "negative"),
        ["[M+HCOO]-", "[M+CH3COO]-", "[M+Cl]-"]
    );
    assert_eq!(p["isotopes"][1]["adduct"], "[M+HCOO]-");
    // butylboronic acid, triethyltin chloride, cacodylic acid
    for (smiles, formula) in [
        ("CCCC[B](O)O", "C4H11BO2"),
        ("CC[Sn](CC)(CC)Cl", "C6H15ClSn"),
        ("C[As](C)(=O)O", "C2H7AsO2"),
    ] {
        let p = card(json!({"spec": format!("smiles:{smiles}")}));
        assert_eq!(p["formula"], formula);
        assert_eq!(names(&p, "negative")[0], "[M-H]-");
        assert_eq!(p["isotopes"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn predictions_are_marked_and_the_pka_groups_are_the_table_ones() {
    let p = card(json!({"spec": "smiles:NCC(=O)O"}));
    assert_eq!(p["predicted"]["logp"]["basis"], "prediction");
    assert_eq!(p["predicted"]["pka"]["basis"], "prediction");
    let g: Vec<(String, String, f64)> = p["predicted"]["pka"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["group"].as_str().unwrap().into(),
                x["kind"].as_str().unwrap().into(),
                x["pka"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        g,
        vec![
            ("carboxylic acid".into(), "acid".into(), 4.5),
            ("aliphatic amine".into(), "base".into(), 10.0)
        ]
    );
    // carboxylate and ammonium: the form at pH 7 has no net charge
    assert_eq!(p["predicted"]["pka"]["charge"], 0);
    // a phenol with a para chlorine: 10 - 1.3 (the shift of the table), still neutral at pH 7
    let q = card(json!({"spec": "smiles:Oc1ccc(Cl)cc1"}));
    assert_eq!(q["predicted"]["pka"]["groups"][0]["pka"], 8.7);
    assert_eq!(q["predicted"]["pka"]["charge"], 0);
}

#[test]
fn the_choices_are_logged_and_the_adduct_is_the_one_given() {
    let p = card(json!({"spec": "smiles:CCO", "adduct": "[M+Na]+", "rt": 3.25}));
    assert_eq!(p["adduct"], "[M+Na]+");
    assert_eq!(p["rt"], 3.25);
    let keys: Vec<&str> = p["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    for k in [
        "spec_kind",
        "smiles",
        "adduct",
        "adducts",
        "isotopes",
        "predicted",
    ] {
        assert!(keys.contains(&k), "{k} in {keys:?}");
    }
    let d = card(json!({"spec": "smiles:CCO"}));
    assert!(d["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["key"] == "adduct" && c["value"].as_str().unwrap().contains("default")));
}

#[test]
fn an_ion_is_not_given_an_adduct_and_says_so() {
    let p = card(json!({"spec": "smiles:C[N+](C)(C)C"}));
    assert_eq!(p["charge"], 1);
    assert!(p["adduct"].is_null());
    assert_eq!(p["adducts"], json!({"positive": [], "negative": []}));
    assert!(p["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["key"] == "charged"));
}

#[test]
fn the_old_parent_reader_takes_the_card_as_a_parent_file() {
    let text = parent_json(
        &json!({"spec": "smiles:OC(=O)c1ccccc1", "adduct": "[M-H]-", "rt": 6.5}).to_string(),
    )
    .unwrap();
    let p = mzlab_feat::parent::parent_of(text.as_bytes()).unwrap();
    assert_eq!(
        (
            p.formula.as_str(),
            p.smiles.as_str(),
            p.adduct.as_str(),
            p.rt
        ),
        ("C7H6O2", "OC(=O)c1ccccc1", "[M-H]-", Some(6.5))
    );
}

#[test]
fn bad_requests_have_their_keys() {
    let key = |r: Value| parent_json(&r.to_string()).unwrap_err().key;
    assert_eq!(key(json!({})), "err.parent.request");
    assert_eq!(
        key(json!({"spec": "smiles:CCO", "colour": 1})),
        "err.parent.request"
    );
    assert_eq!(
        key(json!({"spec": "smiles:CCO", "adduct": "[M+X]+"})),
        "err.parent.adduct"
    );
    assert_eq!(
        key(json!({"spec": "smiles:CCO", "rt": -1})),
        "err.parent.rt"
    );
    let ms2 = |m: Value| key(json!({"spec": "smiles:CCO", "ms2": m}));
    let sha = "a".repeat(64);
    assert_eq!(
        ms2(json!({"file": "f.mzML", "sha256": "abc", "scan": 1})),
        "err.parent.ms2"
    );
    assert_eq!(
        ms2(json!({"file": "f.mzML", "sha256": sha, "scan": 1.5})),
        "err.parent.ms2"
    );
    assert_eq!(ms2(json!({"sha256": sha, "scan": 1})), "err.parent.ms2");
    // the sample of a vendor file: a whole number, written only when given
    for bad in [json!(-1), json!(1.5), json!("2")] {
        assert_eq!(
            ms2(json!({"file": "f.wiff", "sha256": sha, "scan": 1, "sample": bad})),
            "err.parent.ms2"
        );
    }
    let card =
        |m: Value| parent_json(&json!({"spec": "smiles:CCO", "ms2": m}).to_string()).unwrap();
    let with = card(json!({"file": "f.wiff", "sha256": sha, "scan": 1, "sample": 2}));
    assert!(
        with.contains(&format!(
            r#""ms2":{{"file":"f.wiff","sha256":"{sha}","scan":1,"sample":2}}"#
        )),
        "{with}"
    );
    let without = card(json!({"file": "f.wiff", "sha256": sha, "scan": 1, "sample": null}));
    assert!(
        without.contains(&format!(
            r#""ms2":{{"file":"f.wiff","sha256":"{sha}","scan":1}}"#
        )),
        "{without}"
    );
    assert_eq!(key(json!({"spec": "smiles:C(("})), "err.mol.draw.smiles");
    // an InChI that cannot be read
    assert_eq!(
        key(json!({"spec": "InChI=1/CH4/h1H4"})),
        "err.mol.draw.inchi"
    );
    // an isotope-labelled formula is outside the adduct table
    assert_eq!(key(json!({"spec": "smiles:[3H]C"})), "err.parent.formula");
}

#[test]
fn a_structure_file_through_open_gives_the_bytes_of_the_file_fixture() {
    // the file control of the Flow card: open/1 of the bytes, then the card of the molfile text (tests/dati/parent_file.json, also checked
    // against the two .wasm, the app and `mzlab-cli mol parent FILE`)
    use mzlab_feat::chem::structure_file::open_json;
    let fx: Value =
        serde_json::from_str(include_str!("../../../tests/dati/parent_file.json")).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let opened: Value =
            serde_json::from_str(&open_json(&json!({"data": c["bytes_b64"]}).to_string()).unwrap())
                .unwrap();
        let spec = format!("molfile:{}", opened["text"].as_str().unwrap());
        let got = parent_json(&json!({ "spec": spec }).to_string()).unwrap();
        assert_eq!(got, c["parent"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn several_records_are_counted_and_the_first_is_the_card() {
    use mzlab_feat::chem::parent_card::records_in;
    let one = "\n  t\n\n  1  0  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\nM  END\n";
    assert_eq!(records_in(one), 1);
    assert_eq!(records_in(&format!("{one}$$$$\n")), 1);
    assert_eq!(records_in(&format!("{one}$$$$\n{one}$$$$\n{one}")), 3);
    // a `$$$$` inside a data value that is not a line of its own is no separator
    assert_eq!(records_in(&format!("{one}>  <X>\na$$$$\n\n$$$$\n")), 1);
    let p = card(json!({ "spec": format!("molfile:{one}$$$$\n{one}$$$$\n") }));
    assert_eq!(p["formula"], "CH4");
    assert_eq!(p["warnings"][0]["key"], "records");
    let single = card(json!({ "spec": format!("molfile:{one}") }));
    assert!(single["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["key"] != "records"));
}

#[test]
fn a_labelled_compound_has_its_own_masses_and_pattern() {
    let near = |v: &Value, m: f64| (v.as_f64().unwrap() - m).abs() < 1e-3;
    // the only carbon is 13C: no M+1 of carbon is left
    let c13 = card(json!({"spec": "smiles:[13CH4]"}));
    assert!(near(&c13["adducts"]["positive"][0]["mz"], 18.0419), "{c13}");
    let peaks = c13["isotopes"][0]["peaks"].as_array().unwrap();
    assert!(near(&peaks[0]["mz"], 18.0419) && peaks[0]["pct"] == 100.0);
    assert!(peaks[1..].iter().all(|p| p["pct"].as_f64().unwrap() < 0.1));
    // CD3OH: the deuterium counts with its own mass
    let d3 = card(json!({"spec": "smiles:[2H]C([2H])([2H])O"}));
    assert!(near(&d3["adducts"]["positive"][0]["mz"], 36.0523), "{d3}");
    assert!(near(&d3["isotopes"][0]["peaks"][0]["mz"], 36.0523), "{d3}");
}
