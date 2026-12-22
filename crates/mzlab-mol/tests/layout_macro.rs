//! Cis/trans inside a macrocycle: polyene macrolides written with trans ring double bonds must be drawn as written. Public structures
//! from the literature; before the arc repair of `layout::ring_ez` every one of these bonds came out cis.

use mzlab_mol::Mol;

const SMI: &[(&str, &str)] = &[
    ("tacrolimus", "C[C@@H]1CC[C@H]2C[C@@H](/C(=C/C=C/C=C/[C@H](C[C@H](C(=O)[C@H]([C@@H](/C(=C/[C@H](C(=O)C[C@H](OC(=O)[C@@H]3CCCCN3C(=O)C(=O)[C@@]1(O2)O)[C@H](C)C[C@@H]4CC[C@H]([C@@H](C4)OC)O)C)/C)O)OC)C)C)/C)OC"),
    ("amphotericin B", "C[C@H]1/C=C/C=C/C=C/C=C/C=C/C=C/C=C/[C@H]([C@@H](C[C@H]2[C@@H]([C@H](C[C@](O2)(C[C@H](C[C@H]([C@@H](CC[C@H](C[C@H](CC(=O)O[C@H]([C@@H]([C@@H]1O)C)C)O)O)O)O)O)O)O)C(=O)O)O[C@H]3[C@@H]([C@H]([C@@H]([C@H](O3)C)O)N)O)"),
    ("nystatin A1", "C[C@H]1/C=C/C=C/C[C@@H](C[C@H](C[C@H](C[C@@H](C[C@@H](C[C@@H](C[C@H]2[C@@H]([C@H](C[C@](O2)(C[C@@H](C[C@H]([C@@H](CC[C@H](C[C@H](CC(=O)O1)O)O)O)O)O)O)O)C(=O)O)O)O)O)O)O)O[C@H]3[C@@H]([C@H]([C@@H]([C@H](O3)C)O)N)O"),
    ("erythromycin", "CC[C@@H]1[C@@]([C@@H]([C@H](C(=O)[C@@H](C[C@@]([C@@H]([C@H]([C@@H]([C@H](C(=O)O1)C)O[C@H]2C[C@@]([C@H]([C@@H](O2)C)O)(C)OC)C)O[C@H]3[C@@H]([C@H](C[C@H](O3)C)N(C)C)O)(C)O)C)C)O)(C)O"),
    ("rapamycin", "C[C@@H]1CC[C@H]2C[C@H](/C(=C/C=C/C=C/[C@H](C[C@H](C(=O)[C@H]([C@@H](/C(=C/[C@H](C(=O)C[C@H](OC(=O)[C@@H]3CCCCN3C(=O)C(=O)[C@@]1(O2)O)[C@H](C)C[C@@H]4CC[C@H]([C@@H](C4)OC)O)C)/C)O)OC)C)C)/C)OC"),
    ("epothilone B", "CC1=C[C@H](OC(=O)C[C@H](O)C(C)(C)C(=O)[C@@H](C)[C@@H](O)[C@@H](C)CCC[C@]2(C)O[C@H]2C1)c1csc(C)n1"),
];
#[test]
fn a_macrolide_keeps_the_cis_trans_of_its_ring_double_bonds() {
    for (name, smiles) in SMI {
        let mut m = Mol::from_smiles(smiles).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        m.coords = Some(m.layout_2d());
        assert!(
            m.ez_mismatches().is_empty(),
            "{name}: {:?} drawn the wrong way",
            m.ez_mismatches()
        );
        // every defined double bond of the record is drawn, cis/trans included
        let back = Mol::from_molfile(&m.to_molfile("")).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        for s in &m.stereo {
            assert!(back.stereo.contains(s), "{name}: {s:?} lost in the drawing");
        }
    }
}

/// A trans double bond in a ring of seven atoms cannot be drawn as written, and the record says so instead of showing another isomer.
#[test]
fn a_bond_the_layout_cannot_draw_is_reported() {
    let mut m = Mol::from_smiles("C1CCCC/C=C/1").unwrap();
    m.coords = Some(m.layout_2d());
    assert_eq!(m.ez_mismatches(), vec![(5, 6)]);
}
