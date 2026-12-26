//! `sdf/1`: a `.mol` keeps the drawing in one record, an `.sdf` has one record per structure with the mzLab data items; every record reads
//! back through the `mol/1` reader as the structure it came from; bad requests give their error keys.

use mzlab_feat::chem::sdf::sdf_json;
use mzlab_mol::Mol;

fn request(smiles: &str, format: &str, ion: &str) -> String {
    let mf = Mol::from_smiles(smiles).unwrap().to_molfile("");
    format!(
        "{{\"molfile\":{},\"format\":\"{format}\",\"ion\":\"{ion}\",\"name\":\"draw\"}}",
        serde_json::to_string(&mf).unwrap()
    )
}

/// The value of a data item of one SDF record.
fn item<'a>(record: &'a str, key: &str) -> Option<&'a str> {
    let tag = format!("> <{key}>\n");
    record.split(&tag).nth(1).and_then(|r| r.lines().next())
}

#[test]
fn an_sdf_has_one_record_per_structure_with_its_data_items() {
    let out = sdf_json(&request("CC(=O)Nc1ccc(O)cc1.[Na+].[Cl-]", "sdf", "[M+H]+")).unwrap();
    let recs: Vec<&str> = out.split("$$$$\n").filter(|r| !r.is_empty()).collect();
    assert_eq!(recs.len(), 3, "{out}");
    assert!(out.ends_with("$$$$\n"));
    let para = recs[0];
    assert!(para.starts_with("draw\n"));
    assert_eq!(item(para, "MZLAB_FORMULA"), Some("C8H9NO2"));
    assert_eq!(item(para, "MZLAB_EXACT_MASS"), Some("151.06333"));
    assert_eq!(item(para, "MZLAB_ION"), Some("[M+H]+"));
    assert!(
        item(para, "MZLAB_MZ").unwrap().starts_with("152.0706"),
        "{para}"
    );
    assert!(item(para, "MZLAB_HASH").unwrap().starts_with("mol2:"));
    // the drawn ions keep their own m/z (mass - charge x electron), whatever adduct was asked
    assert_eq!(item(recs[1], "MZLAB_FORMULA"), Some("Na+"));
    assert_eq!(item(recs[1], "MZLAB_ION"), Some("drawn"));
    assert_eq!(item(recs[1], "MZLAB_MZ"), Some("22.98922"));
    assert_eq!(item(recs[2], "MZLAB_FORMULA"), Some("Cl-"));
    let whole = Mol::from_smiles("CC(=O)Nc1ccc(O)cc1.[Na+].[Cl-]").unwrap();
    for (r, p) in recs.iter().zip(whole.pieces()) {
        assert_eq!(Mol::from_molfile(r).unwrap().to_json(), p.to_json());
    }
}

#[test]
fn the_hash_is_the_same_for_two_atom_orders_and_no_ion_gives_no_mz() {
    let a = sdf_json(&request("OCC", "sdf", "none")).unwrap();
    let b = sdf_json(&request("CCO", "sdf", "none")).unwrap();
    assert_eq!(item(&a, "MZLAB_HASH"), item(&b, "MZLAB_HASH"));
    assert_eq!(item(&a, "MZLAB_ION"), None);
    assert_eq!(item(&a, "MZLAB_MZ"), None);
    assert_eq!(item(&a, "MZLAB_FORMULA"), Some("C2H6O"));
    let neg = sdf_json(&request("CC(=O)O", "sdf", "[M-H]-")).unwrap();
    assert_eq!(item(&neg, "MZLAB_MZ"), Some("59.01385"));
}

#[test]
fn a_mol_keeps_the_whole_drawing_in_one_record_without_data_items() {
    let out = sdf_json(&request("CCO.[Na+]", "mol", "[M+H]+")).unwrap();
    assert!(out.ends_with("M  END\n") && !out.contains("$$$$") && !out.contains("> <"));
    let back = Mol::from_molfile(&out).unwrap();
    assert_eq!(
        back.to_json(),
        Mol::from_smiles("CCO.[Na+]").unwrap().to_json()
    );
}

#[test]
fn the_stereo_of_a_drawn_molfile_is_kept_in_the_sdf() {
    let g: serde_json::Value = serde_json::from_str(include_str!(
        "../../mzlab-mol/tests/data/golden_molfile.json"
    ))
    .unwrap();
    let mf = g["molfiles"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["mol"].as_str())
        .find(|t| Mol::from_molfile(t).is_ok_and(|m| !m.stereo.is_empty() && m.pieces().len() == 1))
        .unwrap();
    let req = format!(
        "{{\"molfile\":{},\"format\":\"sdf\"}}",
        serde_json::to_string(mf).unwrap()
    );
    let out = sdf_json(&req).unwrap();
    let (a, b) = (
        Mol::from_molfile(&out).unwrap(),
        Mol::from_molfile(mf).unwrap(),
    );
    assert_eq!(a.stereo, b.stereo);
    assert!(!a.stereo.is_empty());
}

#[test]
fn bad_requests_give_their_keys() {
    let key = |r: &str| sdf_json(r).err().map(|e| e.key);
    assert_eq!(key("nope"), Some("error.sdf.request"));
    assert_eq!(key(r#"{"format":"sdf"}"#), Some("error.sdf.request"));
    assert_eq!(key(r#"{"molfile":"x"}"#), Some("error.sdf.molfile"));
    assert_eq!(
        key(&request("CCO", "sdf", "[M+Xe]+")),
        Some("error.sdf.ion")
    );
    assert_eq!(
        key(&request("CCO", "smi", "none")),
        Some("error.sdf.request")
    );
}

#[test]
fn formula_and_mass_are_the_etich_ones_and_the_adducts_the_engine_ones() {
    for smi in [
        "CC(=O)Nc1ccc(O)cc1",
        "[13CH3]C([2H])([2H])O",
        "N",
        "C[NH3+]",
        "OC(=O)CC([O-])=O",
        "[O-]C(=O)CC([O-])=O",
        "ClC(Br)(I)F",
        "[Na+]",
        "OP(=O)(O)OCC(N)=O",
        "c1ccncc1S",
    ] {
        let m = Mol::from_smiles(smi).unwrap();
        let atoms: Vec<String> = m
            .atoms
            .iter()
            .map(|a| {
                format!(
                    "{{\"el\":\"{}\",\"iso\":{},\"h\":{},\"q\":{}}}",
                    a.el, a.iso, a.h, a.chg
                )
            })
            .collect();
        let etich: serde_json::Value = serde_json::from_str(
            &mzlab_feat::chem::labels::labels_json(&format!(
                "{{\"structures\":[[{}]]}}",
                atoms.join(",")
            ))
            .unwrap(),
        )
        .unwrap();
        let e = &etich["structures"][0];
        let (f, q, mass) = mzlab_feat::chem::sdf::formula(&m);
        assert_eq!(f, e["text"].as_str().unwrap(), "{smi}");
        assert_eq!(q, e["charge"].as_i64().unwrap(), "{smi}");
        assert!(
            (mass - e["mass"].as_f64().unwrap()).abs() < 1e-9,
            "{smi}: {mass} {}",
            e["mass"]
        );
    }
    // the nuclide table's Na is 4e-7 Da off the engine's `MASS` table: below the five decimals of MZLAB_MZ
    for (name, shift) in mzlab_core::elements::adducts() {
        let mine = mzlab_feat::chem::sdf::adduct_shift(name).unwrap();
        assert!((mine - shift).abs() < 1e-6, "{name}: {mine} {shift}");
    }
}

/// A methyl on a `*` atom that may sit on ring atoms 1, 3 or 5 (V3000 `ENDPTS ... ATTACH=ANY`), invented coordinates.
const VARIABLE: &str = "
  v

  0  0  0     0  0            999 V3000
M  V30 BEGIN CTAB
M  V30 COUNTS 8 7 0 0 0
M  V30 BEGIN ATOM
M  V30 1 C 0 1 0 0
M  V30 2 C 0.9 0.5 0 0
M  V30 3 C 0.9 -0.5 0 0
M  V30 4 C 0 -1 0 0
M  V30 5 C -0.9 -0.5 0 0
M  V30 6 C -0.9 0.5 0 0
M  V30 7 C 3 0 0 0
M  V30 8 * 1.4 0 0 0
M  V30 END ATOM
M  V30 BEGIN BOND
M  V30 1 1 1 2
M  V30 2 2 2 3
M  V30 3 1 3 4
M  V30 4 2 4 5
M  V30 5 1 5 6
M  V30 6 2 6 1
M  V30 7 1 8 7 ENDPTS=(3 1 3 5) ATTACH=ANY
M  V30 END BOND
M  V30 END CTAB
M  END
";

#[test]
fn a_variable_attachment_is_written_back_as_endpts_in_a_mol_and_an_sdf() {
    for format in ["mol", "sdf"] {
        let req = format!(
            "{{\"molfile\":{},\"format\":\"{format}\",\"ion\":\"none\",\"name\":\"v\"}}",
            serde_json::to_string(VARIABLE).unwrap()
        );
        let out = sdf_json(&req).unwrap();
        let text = out.as_str();
        assert!(
            text.contains("ENDPTS=(3 1 3 5) ATTACH=ANY"),
            "{format}: {text}"
        );
        if format == "sdf" {
            assert_eq!(item(text, "MZLAB_FORMULA"), Some("C7H8"), "{text}");
        }
    }
}

#[test]
fn a_structure_with_a_bracket_delta_has_the_numbers_of_structure_plus_delta() {
    let mf = Mol::from_smiles("CCO.CCN").unwrap().to_molfile("");
    let ask = |deltas: &str, format: &str| {
        sdf_json(&format!(
            "{{\"molfile\":{},\"format\":\"{format}\",\"ion\":\"[M+H]+\",\"deltas\":{deltas}}}",
            serde_json::to_string(&mf).unwrap()
        ))
    };
    let out = ask(r#"[[2,"+O"],[3,"+O -2H"]]"#, "sdf").unwrap();
    let recs: Vec<&str> = out.split("$$$$\n").filter(|r| !r.is_empty()).collect();
    assert_eq!(item(recs[0], "MZLAB_FORMULA"), Some("C2H4O3"), "{out}");
    let same = sdf_json(&request("OCC(=O)O", "sdf", "[M+H]+")).unwrap();
    for k in ["MZLAB_FORMULA", "MZLAB_EXACT_MASS", "MZLAB_ION", "MZLAB_MZ"] {
        assert_eq!(item(recs[0], k), item(&same, k), "{k}");
    }
    assert_eq!(item(recs[0], "MZLAB_DELTA"), Some("+O +O -H2"));
    assert_eq!(item(recs[0], "MZLAB_HASH"), None);
    // the other structure keeps its own numbers and its hash
    assert_eq!(item(recs[1], "MZLAB_FORMULA"), Some("C2H7N"));
    assert_eq!(item(recs[1], "MZLAB_DELTA"), None);
    assert!(item(recs[1], "MZLAB_HASH").is_some());
    assert_eq!(ask("[]", "sdf"), ask("[[1,\"\"]]", "sdf"));
    assert_eq!(ask("[[1,\"+O\"]]", "mol"), ask("[]", "mol"));
    let key = |d: &str| ask(d, "sdf").err().map(|e| e.key);
    assert_eq!(key("[[9,\"+O\"]]"), Some("error.sdf.request"));
    assert_eq!(key("[[0,\"+O\"]]"), Some("error.sdf.request"));
    assert_eq!(key("[\"+O\"]"), Some("error.sdf.request"));
    assert_eq!(key("[[1,\"-Cl\"]]"), Some("error.grafo.delta.neg"));
}
