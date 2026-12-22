//! One `can()` per molecule, whatever Kekule form was written. Which bonds of an aromatic ring carry the double bond is a choice of the
//! writing, so two writings of one structure must give one identity string and one canonical record.

use mzlab_mol::Mol;

/// The same molecule written with an aromatic ring and with an explicit Kekule form.
const PAIRS: &[(&str, &str)] = &[
    ("c1ccccc1", "C1=CC=CC=C1"),
    ("Oc1ccccc1Cl", "C1=CC=C(C(=C1)O)Cl"),
    ("Cc1ccccc1", "CC1=CC=CC=C1"),
    ("c1ccc2ccccc2c1", "C1=CC2=CC=CC=C2C=C1"),
    ("c1cc[nH]c1", "C1=CNC=C1"),
    ("c1ccc2[nH]ccc2c1", "C1=CC2=C(C=C1)NC=C2"),
    ("Cn1cnc2c1c(=O)n(C)c(=O)n2C", "CN1C=NC2=C1C(=O)N(C)C(=O)N2C"),
    ("c1ccc(-c2ccccc2)cc1", "C1=CC=C(C2=CC=CC=C2)C=C1"),
    ("O=c1cc[nH]c(=O)[nH]1", "O=C1C=CNC(=O)N1"),
    ("c1ccc2c(c1)ccc1ccccc12", "C1=CC2=CC=C3C=CC=CC3=C2C=C1"),
];

#[test]
fn two_kekule_forms_of_one_molecule_give_one_identity() {
    for &(a, b) in PAIRS {
        let (x, y) = (
            Mol::from_smiles(a).unwrap_or_else(|e| panic!("{a}: {e:?}")),
            Mol::from_smiles(b).unwrap_or_else(|e| panic!("{b}: {e:?}")),
        );
        assert_eq!(x.can(), y.can(), "{a} vs {b}");
        assert_eq!(
            x.canonical().core_json(),
            y.canonical().core_json(),
            "{a} vs {b}"
        );
    }
}

/// The identity does not move when the atoms are only renumbered, with either writing.
#[test]
fn renumbering_the_atoms_keeps_the_identity() {
    for &(a, b) in PAIRS {
        for s in [a, b] {
            let m = Mol::from_smiles(s).unwrap();
            let back: Vec<u32> = (0..m.atoms.len() as u32).rev().collect();
            let r = m.renumbered(&back).expect("a permutation");
            assert_eq!(m.can(), r.can(), "{s} renumbered");
        }
    }
}

/// The canonical record carries a real Kekule form: single and double bonds, never the "aromatic" label the search uses inside.
#[test]
fn the_canonical_record_keeps_single_and_double_bonds() {
    for &(a, _) in PAIRS {
        let c = Mol::from_smiles(a).unwrap().canonical();
        assert!(c.bonds.iter().all(|b| (1..=3).contains(&b.o)), "{a}");
        c.validate().unwrap_or_else(|e| panic!("{a}: {e:?}"));
    }
}
