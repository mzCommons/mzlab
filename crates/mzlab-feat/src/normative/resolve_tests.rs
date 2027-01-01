//! The formula and mass of a SusDat record: the MS-ready ion of a salt, and organometals whose two-letter symbols stay one element.

use super::*;

fn sus(key: &str, ms_smiles: &str, formula: &str, mass: &str) -> Sus {
    Sus {
        key: key.into(),
        ms_smiles: ms_smiles.into(),
        smiles: ms_smiles.into(),
        formula: formula.into(),
        mass: mass.into(),
        ..Sus::default()
    }
}

fn found(res: &Resolver, cas: &str) -> Found {
    match res.resolve("L", "1", cas, "", "") {
        Res::Found(f) => f,
        Res::Unresolved(why) => panic!("{why}"),
    }
}

const KEY: &str = "AAAAAAAAAAAAAA-UHFFFAOYSA-M";

#[test]
fn a_salt_without_ms_ready_key_takes_formula_and_mass_of_the_ion() {
    let mut res = Resolver::default();
    let mut s = sus(KEY, "CC[N+](CC)(CC)CC", "C8H20ClN", "165.128");
    s.smiles = "[Cl-].CC[N+](CC)(CC)CC".into();
    res.susdat.insert("1-00-1".into(), vec![s]);
    let f = found(&res, "1-00-1");
    assert_eq!((f.formula.as_str(), f.form), ("C8H20N", "salt"));
    assert!(f.mono_mass.starts_with("130.159"), "{}", f.mono_mass);
}

#[test]
fn tin_and_nickel_stay_one_element() {
    assert_eq!(hill("C18H16OSn"), "C18H16OSn");
    assert_eq!(hill("Cl2Ni"), "Cl2Ni");
}

#[test]
fn a_checked_key_brings_the_structure_susdat_has() {
    let mut res = Resolver::default();
    res.curated
        .insert(("L".into(), "1".into(), "1-00-2".into()), KEY.into());
    assert_eq!(found(&res, "1-00-2").mono_mass, "");
    res.sus_key
        .insert(KEY.into(), vec![sus(KEY, "CCO", "C2H6O", "46.041865")]);
    let f = found(&res, "1-00-2");
    assert_eq!(
        (f.by, f.formula.as_str(), f.mono_mass.as_str()),
        ("curated", "C2H6O", "46.041865")
    );
}
