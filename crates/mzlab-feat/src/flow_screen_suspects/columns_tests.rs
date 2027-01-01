//! Tests of `columns` through `Source::open`: the headers of public lists and the formula of a SMILES. The compounds are textbook ones.

use super::super::source::{Entry, Source};

fn rows(csv: &str) -> (Vec<Entry>, usize) {
    let s = Source::open("list.csv", csv.as_bytes(), ("", "")).unwrap();
    (s.search(500.0, 1e6), s.skipped)
}

#[test]
fn the_header_of_a_public_list_gives_names_and_formulas() {
    let (r, skipped) = rows(
        "DTXSID,PREFERRED_NAME,CASRN,INCHIKEY,SMILES,MOLECULAR_FORMULA,MONOISOTOPIC_MASS\n\
         X1,Resorcinol,1,GHMLBKRAJCXXBS-UHFFFAOYSA-N,OC1=CC(O)=CC=C1,C6H6O2,110.036779\n\
         X2,Hydroquinone,2,QIGBRXMKCJKVMJ-UHFFFAOYSA-N,OC1=CC=C(O)C=C1,C6H6O2,110.036779\n",
    );
    let of: Vec<_> = r
        .iter()
        .map(|e| (e.name.as_str(), e.formula.as_str()))
        .collect();
    assert_eq!(of, [("Resorcinol", "C6H6O2"), ("Hydroquinone", "C6H6O2")]);
    assert_eq!(skipped, 0);
}

#[test]
fn the_names_of_mzlab_win_over_the_others() {
    let (r, _) =
        rows("Compound,name,Molecular formula,formula,smiles\nwrong,right,CH4,C2H6O,CCO\n");
    assert_eq!(
        (r[0].name.as_str(), r[0].formula.as_str()),
        ("right", "C2H6O")
    );
    // no name of mzLab: the preferred one, wherever it stands
    let (r, _) =
        rows("Substance name,Preferred name,Canonical SMILES,Exact mass\nb,a,CCO,46.0419\n");
    assert_eq!(r[0].name, "a");
}

#[test]
fn a_row_with_only_a_smiles_is_searched_by_its_formula() {
    let (r, skipped) =
        rows("name,smiles\nethanol,CCO\nsalt,CC(=O)[O-].[Na+]\ncation,C[N+](C)(C)C\n");
    assert_eq!((r.len(), skipped), (3, 0));
    assert_eq!(
        (r[1].name.as_str(), r[1].formula.as_str()),
        ("salt", "C2H4O2")
    );
    assert_eq!(r[2].formula, "C4H12N");
    assert_eq!(r[0].formula, "C2H6O");
    assert!((r[0].mass - 46.041865).abs() < 1e-5);
}

/// The mass of the list stays; a formula that does not have that mass is not written.
#[test]
fn the_formula_of_a_smiles_must_have_the_mass_of_the_list() {
    let (r, _) = rows("name,smiles,mass\nethanol,CCO,46.042\nother,CCO,60.0\n");
    let of: Vec<_> = r.iter().map(|e| (e.formula.as_str(), e.mass)).collect();
    assert_eq!(of, [("C2H6O", 46.042), ("", 60.0)]);
}

#[test]
fn singly_charged_structures_match_only_the_bare_ion() {
    use super::super::{adducts_for, search, Params};
    use mzlab_core::elements;
    let p = Params::from_params(&[]);
    let formula = elements::parse_formula("C4H12N").unwrap();
    let mass = elements::mass(&formula);
    let mzs = [mass - elements::ELECTRON, mass + crate::adducts::PROTON];
    for ion in [
        "C[N+](C)(C)C",
        "[Cl-].C[N+](C)(C)C",
        "C[N+](C)(C)C.C[N+](C)(C)C.[O-]S([O-])(=O)=O",
        "C[N+](C)(C)C.[Cl-].O",
    ] {
        let csv = format!("name,smiles\nsynthetic,{ion}\n");
        let sources = [Source::open("test.csv", csv.as_bytes(), ("", "")).unwrap()];
        let adducts = adducts_for(&p.adducts, 1, &sources).unwrap();
        let (hits, _) = search(&p, &sources, &adducts, (&mzs, &[1.0, 1.0]), None);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].feature, hits[0].adduct), (1, "[M]+"));
        assert_eq!(hits[0].delta(), 0.0);
        assert!(adducts_for("[M]+", -1, &sources).is_err());
    }
}

#[test]
fn amine_salts_keep_neutral_adducts_and_dications_are_skipped() {
    let (entries, skipped) = rows("name,smiles,formula\namine,C[NH+](C)C.[Cl-],C3H10ClN\ndouble,C[N+](C)(C)C[N+](C)(C)C.[Cl-].[Cl-],C7H18Cl2N2\n");
    assert_eq!((entries.len(), skipped), (1, 1));
    assert_eq!(entries[0].formula, "C3H9N");
    assert!(!entries[0].bare_cation);
    let (entries, _) =
        rows("name,smiles,formula\namine,C[NH+](C)C.C[NH+](C)C.[O-]S([O-])(=O)=O,C6H20N2O4S\n");
    assert_eq!(entries[0].formula, "C3H9N");
}

/// The formula of the row, or a counter-ion of at most two carbons, says which ion is the compound.
#[test]
fn the_compound_of_a_salt_is_searched_not_its_counterion() {
    for (smiles, formula, expected) in [
        (
            "[NH3+]C(CO)(CO)CO.[O-]C(=O)c1ccccc1Nc1ccccc1",
            "C13H11NO2",
            "C13H11NO2",
        ),
        (
            "C[NH2+]C.[O-]C(=O)COc1ccc(Cl)cc1Cl",
            "C8H6Cl2O3",
            "C8H6Cl2O3",
        ),
        ("C[NH2+]C.[O-]C(=O)COc1ccc(Cl)cc1Cl", "", "C8H6Cl2O3"),
        ("C[N+](C)(C)CCO.[O-]C(=O)c1ccccc1O", "C7H6O3", "C7H6O3"),
        ("[Na+].[O-]S(=O)(=O)c1ccccc1", "C6H5NaO3S", "C6H6O3S"),
        ("[Ca+2].CC(=O)[O-].[O-]C(C)=O", "C4H6CaO4", "C2H4O2"),
        ("[Na+].[Na+].[O-]C([O-])=O", "CNa2O3", "CNa2O3"),
        ("[O-]C(=O)c1ccccc1", "C7H5O2", "C7H6O2"),
        ("C[NH+](C)C.[Cl-]", "C3H10ClN", "C3H9N"),
        ("CC[NH+](CC)CC.CC(=O)[O-]", "C8H19NO2", "C6H15N"),
    ] {
        let (r, skipped) = rows(&format!("name,smiles,formula\nx,{smiles},{formula}\n"));
        assert_eq!((r.len(), skipped), (1, 0), "{smiles}");
        assert_eq!(r[0].formula, expected, "{smiles}");
        assert_eq!(r[0].name, "x");
    }
}

#[test]
fn a_salt_of_two_compounds_is_searched_as_both_each_by_its_side() {
    let (r, _) = rows("name,smiles\npair,CCCC[N+](CCCC)(CCCC)CCCC.[O-]S(=O)(=O)c1ccccc1\n");
    let of: Vec<_> = r
        .iter()
        .map(|e| (e.name.as_str(), e.formula.as_str(), e.bare_cation))
        .collect();
    assert_eq!(
        of,
        [
            ("pair (anion)", "C6H6O3S", false),
            ("pair (cation)", "C16H36N", true)
        ]
    );
}

#[test]
#[cfg(feature = "attributio")]
fn packed_salt_matches_the_bare_ion_even_with_a_custom_neutral_adduct_list() {
    use super::super::{adducts_for, search, Params};
    use crate::normative::pack::{build_rows, raw_of, sorted};
    use mzlab_core::{elements, json};
    let mass = |f| elements::mass(&elements::parse_formula(f).unwrap());
    let csv = format!("inchikey_skeleton;inchikey;name;cas;formula;mono_mass;list_attribute;entry_ref;ec;form;status;smiles\nAAAAAAAAAAAAAA;;sample;;C4H12ClN;{};;one;;salt;screenable;C[N+](C)(C)C.[Cl-]\n",mass("C4H12ClN"));
    let (rows, skipped) = build_rows(&[("SYN", &csv)]).unwrap();
    assert_eq!((rows.len(), skipped), (1, 0));
    let list = json::parse(br#"{"id":"SYN","tags":{"status":"in_force"}}"#).unwrap();
    let bytes = raw_of(&sorted(&rows), &[&list]).unwrap();
    let sources = [Source::open_imported("sample.mzsus", &bytes).unwrap()];
    let p = Params::from_params(&[]);
    let adducts = adducts_for("[M+H]+", 1, &sources).unwrap();
    let m = mass("C4H12N");
    let mzs = [m - elements::ELECTRON, m + crate::adducts::PROTON];
    let (hits, _) = search(&p, &sources, &adducts, (&mzs, &[1.0, 1.0]), None);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].feature, hits[0].adduct), (1, "[M]+"));
}

#[test]
#[cfg(feature = "attributio")]
fn a_packed_salt_is_indexed_by_its_compound_and_a_salt_of_two_stays_listed() {
    use crate::normative::pack::{build_rows, raw_of, sorted};
    use mzlab_core::{elements, json};
    let mass = |f: &str| elements::mass(&elements::parse_formula(f).unwrap());
    let row = |key: &str, formula: &str, smiles: &str| {
        format!(
            "{key};;sample;;{formula};{};;one;;salt;screenable;{smiles}\n",
            mass(formula)
        )
    };
    let csv = format!(
        "inchikey_skeleton;inchikey;name;cas;formula;mono_mass;list_attribute;entry_ref;ec;form;status;smiles\n{}{}",
        row("AAAAAAAAAAAAAA", "C6H5NaO3S", "[Na+].[O-]S(=O)(=O)c1ccccc1"),
        row("BBBBBBBBBBBBBB", "C22H41NO3S", "CCCC[N+](CCCC)(CCCC)CCCC.[O-]S(=O)(=O)c1ccccc1"),
    );
    let (rows, skipped) = build_rows(&[("SYN", &csv)]).unwrap();
    assert_eq!((rows.len(), skipped), (2, 0));
    let list = json::parse(br#"{"id":"SYN","tags":{"status":"in_force"}}"#).unwrap();
    let bytes = raw_of(&sorted(&rows), &[&list]).unwrap();
    let source = Source::open_imported("sample.mzsus", &bytes).unwrap();
    for (formula, found) in [("C6H6O3S", 1), ("C16H36N", 0), ("C22H41NO3S", 1)] {
        assert_eq!(source.search(mass(formula), 1.0).len(), found, "{formula}");
    }
}

#[test]
fn counterions_and_protonated_salts_preserve_the_listed_parent() {
    for (salt, parent) in [
        ("CC(=O)[O-].CC(=O)[O-].[Ca+2]", "C2H4O2"),
        ("C[NH3+].C[NH3+].[O-]S([O-])(=O)=O", "CH5N"),
        ("[NH3+]CC[NH3+].[Cl-].[Cl-]", "C2H8N2"),
        ("C[N+](C)(C)C.C[N+](C)(C)C.[O-]S([O-])(=O)=O", "C4H12N"),
    ] {
        let (entries, skipped) = rows(&format!("name,smiles,formula\nexample,{salt},{parent}\n"));
        assert_eq!((entries.len(), skipped), (1, 0), "{salt}");
        assert_eq!(entries[0].formula, parent);
    }
}
