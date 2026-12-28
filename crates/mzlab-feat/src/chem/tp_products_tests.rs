//! The structures of small invented products, checked by hand against their canonical identity.

use super::*;
use std::collections::BTreeSet;

fn change(parent: &str, product: &str) -> Vec<Product> {
    let rec = |s: &str| Record::from_smiles(s).unwrap();
    let formula = |s: &str| Mol::from_record(&rec(s), true).unwrap().formula();
    let kinds = kinds_of(&formula(parent), &formula(product)).expect("a known change");
    products(&rec(parent), kinds)
}

fn ids<'a>(smiles: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let id = |s: &str| {
        let mut r = Record::from_smiles(s).unwrap();
        r.stereo.clear();
        r.can()
    };
    smiles.into_iter().map(id).collect()
}

/// The products of `parent` are exactly `expected`; the change is the one that gives the first of them.
fn check(parent: &str, expected: &[&str]) {
    let got = change(parent, expected[0]);
    let smiles: Vec<&str> = got.iter().map(|p| p.smiles.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "{parent}: {smiles:?}");
    assert_eq!(
        ids(smiles.iter().copied()),
        ids(expected.iter().copied()),
        "{parent}: {smiles:?}"
    );
}

#[test]
fn an_oxygen_goes_on_every_position_once() {
    // toluene: ring o, m, p and the methyl
    check(
        "Cc1ccccc1",
        &["Oc1ccccc1C", "Cc1cccc(O)c1", "Cc1ccc(O)cc1", "OCc1ccccc1"],
    );
    check("CSC", &["CS(=O)C", "CSCO"]);
    check("CS(=O)C", &["CS(=O)(=O)C", "CS(=O)CO"]);
    check("CN(C)C", &["C[N+](C)(C)[O-]", "CN(C)CO"]);
    check("CNC", &["CN(O)C", "CNCO"]);
    check("CC=CC", &["CC1OC1C", "OCC=CC"]);
    check(
        "c1ccncc1",
        &["[O-][n+]1ccccc1", "Oc1ccccn1", "Oc1cccnc1", "Oc1ccncc1"],
    );
}

#[test]
fn hydrogens_leave_a_bond_or_an_alcohol() {
    check("CCC(O)C", &["C=CC(O)C", "CC=C(O)C", "CCC(O)=C", "CCC(=O)C"]);
    check("CC(=O)CC=C", &["CC(O)CC=C", "CC(=O)CCC"]);
    check("CC(O)CC", &["C=CCC", "CC=CC"]);
}

#[test]
fn water_adds_to_a_double_bond_a_nitrile_an_epoxide_and_a_lactone() {
    check("CCC=C", &["CCC(O)C", "CCCCO"]);
    check("CC#N", &["CC(=O)N"]);
    check("C1OC1C", &["OCC(O)C"]);
    check("O=C1CCCO1", &["OC(=O)CCCO"]);
    check("O=C1CCCN1", &["OC(=O)CCCN"]);
}

#[test]
fn groups_leave_or_are_replaced() {
    check("COc1ccc(N(C)C)cc1", &["Oc1ccc(N(C)C)cc1", "COc1ccc(NC)cc1"]);
    check("CCNC(C)C", &["NC(C)C"]);
    check("CCNC(C)C", &["CCN"]);
    check("CC(C)(C)NC", &["CN"]);
    check("Clc1ccccc1", &["Oc1ccccc1"]);
    check("Clc1ccccc1", &["c1ccccc1"]);
    check("Nc1ccccc1", &["Oc1ccccc1"]);
    check("OC(=O)Cc1ccccc1", &["Cc1ccccc1"]);
    check("CC(N)C", &["CC(=O)C"]);
    check("CCc1ccccc1", &["OC(=O)Cc1ccccc1"]);
}

#[test]
fn groups_are_added() {
    check("OCCN", &["COCCN", "OCCNC"]);
    check("OCCN", &["CC(=O)OCCN", "OCCNC(C)=O"]);
    // an acid takes neither an acetyl nor a sulfate
    check("OC(=O)CO", &["OC(=O)COS(=O)(=O)O"]);
    check("Oc1ccccc1", &["O=C(O)C1OC(Oc2ccccc2)C(O)C(O)C1O"]);
    check("c1ccccc1", &["Clc1ccccc1"]);
    check("c1ccccc1", &["Brc1ccccc1"]);
}

#[test]
fn equivalent_positions_are_one_structure_with_all_its_atoms() {
    let p = change("Cc1ccccc1", "Oc1ccccc1C");
    let ring: BTreeSet<Vec<usize>> = p.iter().map(|x| x.atoms.clone()).collect();
    assert_eq!(
        ring,
        BTreeSet::from([vec![0], vec![2, 6], vec![3, 5], vec![4]])
    );
}

#[test]
fn the_gain_of_all_the_atoms_is_the_mass_of_the_change() {
    let mass = |el: &str| mzlab_core::elements::mass_of(el).unwrap();
    for (parent, product, delta) in [
        ("Cc1ccccc1", "OCc1ccccc1", mass("O")),
        ("COc1ccccc1", "Oc1ccccc1", -mass("C") - 2.0 * mass("H")),
        (
            "Clc1ccccc1",
            "Oc1ccccc1",
            mass("O") + mass("H") - mass("Cl"),
        ),
        ("CC(N)C", "CC(=O)C", mass("O") - mass("N") - 3.0 * mass("H")),
    ] {
        for p in change(parent, product) {
            assert_eq!(p.gain.len(), p.graph.atoms.len());
            let sum: f64 = p.gain.iter().sum();
            assert!((sum - delta).abs() < 1e-9, "{parent} {}: {sum}", p.smiles);
        }
    }
}

#[test]
fn a_new_group_that_does_not_last_is_marked() {
    let weak = |parent: &str, product: &str| -> BTreeSet<String> {
        let p = change(parent, product);
        ids(p.iter().filter(|p| p.unstable).map(|p| p.smiles.as_str()))
    };
    assert_eq!(weak("CCN(C)C", "OCCN(C)C"), ids(["CC(O)N(C)C", "CCN(C)CO"]));
    // next to a carbonyl or a ring the same group lasts
    assert_eq!(weak("CNC(C)=O", "OCNC(C)=O"), ids([]));
    assert_eq!(weak("COC", "OCOC"), ids(["OCOC"]));
    assert_eq!(weak("CCC(O)C", "CCC(=O)C"), ids(["CC=C(O)C", "CCC(O)=C"]));
    // what the parent already had does not count
    assert_eq!(weak("OCOCc1ccccc1", "OCOCc1ccccc1O").len(), 2);
}

#[test]
fn an_unknown_change_or_a_mixture_gives_nothing() {
    let f = |s: &str| mzlab_core::elements::parse_formula(s).unwrap();
    assert!(kinds_of(&f("C6H6"), &f("C6H6")).is_none());
    assert!(kinds_of(&f("C6H6"), &f("C6H6P")).is_none());
    assert!(products(&Record::from_smiles("CC.CC").unwrap(), &["aliphatic_oh"]).is_empty());
}

#[test]
fn the_smiles_is_short_and_reads_back_as_the_same_structure() {
    let parents = [
        "COc1ccc(CCN(C)C)cc1",
        "CC(=O)Nc1ccc(S(=O)(=O)N(C)CC)cc1Cl",
        "C[n+]1ccccc1CSc1ncc[nH]1",
        "O=[N+]([O-])c1cc(Br)cc(C(=O)OP(C)(=O)OCC#N)c1",
        "[13CH3]N(C)c1nc(F)c2ccccc2n1",
    ];
    for parent in parents {
        let rec = Record::from_smiles(parent).unwrap();
        let back = Record::from_smiles(&short::smiles(&rec).unwrap().0).unwrap();
        assert_eq!(back.can(), rec.can(), "{parent}");
        for p in CHANGES.iter().flat_map(|c| products(&rec, c.1)) {
            let back = Record::from_smiles(&p.smiles).unwrap();
            let formula = Mol::from_record(&back, true).unwrap().formula();
            let text = mzlab_core::elements::fmt;
            assert_eq!(text(&formula), text(&p.graph.formula()), "{}", p.smiles);
            let brackets = ["[C]", "[CH]", "[CH2]", "[OH]"];
            assert!(
                !brackets.iter().any(|b| p.smiles.contains(b)),
                "{}",
                p.smiles
            );
        }
    }
    let radical = Record::from_smiles("C[CH2]").unwrap();
    assert_eq!(short::smiles(&radical).unwrap().0, "C[CH2]");
}

#[test]
fn the_elements_gained_weigh_what_the_mass_says_and_add_up_to_the_change() {
    let parent = Record::from_smiles("COc1ccc(CC(=O)NC(C)C)cc1Cl").unwrap();
    let all: Vec<&'static str> = changes().flat_map(|c| c.1.iter().copied()).collect();
    let made = products(&parent, &all);
    assert!(made.len() > 15);
    let before = Mol::from_record(&parent, true).unwrap().formula();
    for p in &made {
        let mut sum: BTreeMap<&str, i64> = BTreeMap::new();
        for (mass, list) in p.gain.iter().zip(&p.gained) {
            let weighed: f64 = list
                .iter()
                .map(|(el, n)| mzlab_core::elements::mass_of(el).unwrap() * *n as f64)
                .sum();
            assert!((weighed - mass).abs() < 1e-6, "{}: {list:?}", p.smiles);
            for (el, n) in list {
                *sum.entry(el).or_default() += n;
            }
        }
        for (el, n) in p.graph.formula() {
            *sum.entry(Box::leak(el.into_boxed_str())).or_default() -= n as i64;
        }
        for (el, n) in &before {
            *sum.entry(el).or_default() += *n as i64;
        }
        assert!(sum.values().all(|n| *n == 0), "{}: {sum:?}", p.smiles);
    }
}

#[test]
fn the_smiles_writes_the_atoms_in_the_order_it_says() {
    let parent = Record::from_smiles("COc1ccc(CC(=O)NC(C)C)cc1Cl").unwrap();
    for p in products(&parent, &["aromatic_oh", "demethyl", "dechloro_oh"]) {
        let read = Record::from_smiles(&p.smiles).unwrap();
        let there: Vec<&str> = read.atoms.iter().map(|a| a.el.as_str()).collect();
        let said: Vec<&str> = (p.written.iter())
            .map(|i| p.graph.atoms[*i as usize].el.as_str())
            .collect();
        assert_eq!(there, said, "{}", p.smiles);
    }
}
