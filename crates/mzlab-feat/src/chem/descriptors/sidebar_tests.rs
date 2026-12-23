use super::measure;
use mzlab_mol::Mol;
fn result(s: &str) -> serde_json::Value {
    let mol = Mol::from_smiles(s).unwrap();
    let answer = measure(&mol, true).unwrap();
    serde_json::from_str::<serde_json::Value>(&answer).unwrap()["sidebar"].clone()
}

#[test]
fn parity_uses_the_neutral_parent() {
    for (s, dbe, delta, neutral) in [
        ("C[NH3+]", 0, -1, "CN"),
        ("CC(=O)[O-]", 1, 1, "CC(=O)O"),
        ("c1ccccc1", 4, 0, "c1ccccc1"),
        ("C#N", 2, 0, "C#N"),
    ] {
        let v = result(s);
        assert_eq!(v["dbe"], dbe);
        assert_eq!(v["nitrogenRule"], true);
        assert_eq!(v["neutral"]["hydrogenDelta"], delta);
        let expected = result(neutral);
        for key in ["logp", "tpsa", "hbd", "hba"] {
            assert!(v["neutral"][key].is_number());
            assert_eq!(v["neutral"][key], expected["neutral"][key]);
        }
        if delta != 0 {
            let parent = Mol::from_molfile(v["neutral"]["molfile"].as_str().unwrap()).unwrap();
            assert!(parent.atoms.iter().all(|a| a.chg == 0));
            assert_eq!(parent.atoms, Mol::from_smiles(neutral).unwrap().atoms);
        }
    }
}

#[test]
fn exclusions_are_explicit() {
    for (s, reason) in [
        ("C[N+](C)(C)C", "ambiguousIon"),
        ("C[NH3+].[Cl-]", "disconnected"),
        ("[NH3+]CC[O-]", "multipleCharges"),
        ("[CH3]", "radical"),
    ] {
        let v = result(s);
        assert_eq!(v["reason"], reason, "{s}");
        assert!(v["neutral"].is_null() && v["nitrogenRule"].is_null());
    }
    let v = result("[13CH3]C");
    assert_eq!(v["dbe"], 0);
    assert_eq!(v["reason"], "isotope");
    assert!(v["nitrogenRule"].is_null());
    let mut mol = Mol::from_smiles("C").unwrap();
    mol.atoms[0].h = 5;
    let answer = measure(&mol, true).unwrap();
    assert!(answer.contains("\"reason\":\"valence\""));
}
