//! The pieces and their ions checked by hand on small molecules; the masses are worked out from the formulas.

use super::*;

fn explained(smiles: &str, depth: usize, pol: &str, mz: f64) -> f64 {
    let t = FragmentTree::new(smiles).unwrap();
    t.explain(depth, pol, &[mz], Tolerance::default())[0]
}

#[test]
fn one_cut_of_a_chain_gives_the_two_sides_of_each_bond() {
    // propane: C | CC and CC | C, and the whole molecule
    assert_eq!(FragmentTree::new("CCC").unwrap().pieces(1).len(), 5);
    assert_eq!(FragmentTree::new("CCC").unwrap().pieces(0).len(), 1);
}

#[test]
fn a_ring_opens_into_two_arcs() {
    // cyclopropane: each atom alone, each pair, the whole ring
    assert_eq!(FragmentTree::new("C1CC1").unwrap().pieces(1).len(), 7);
}

#[test]
fn a_ring_fragment_needs_the_ring_cut() {
    // tetralin C10H12, loss of ethene (retro Diels-Alder): C8H8 + H+ = 105.0699
    assert!(explained("C1CCc2ccccc2C1", 1, "POS", 105.0699) > 0.0);
    // the chain of ethylbenzene has no such piece outside its bonds: C5H5+ (65.0386) asks for the ring to open
    assert_eq!(explained("CCc1ccccc1", 0, "POS", 65.0386), 0.0);
}

#[test]
fn an_even_electron_ion_counts_more_than_a_radical() {
    // toluene without a hydrogen moved, benzyl side: C6H5 of the C-C cut as C6H5+ (77.0386, even) and C6H6+. (78.0464, odd)
    let (even, odd) = (
        explained("Cc1ccccc1", 1, "POS", 77.0386),
        explained("Cc1ccccc1", 1, "POS", 78.0464),
    );
    assert!(even > odd && odd > 0.0, "{even} {odd}");
}

#[test]
fn the_molecule_ion_is_explained_without_cuts() {
    // caffeine C8H10N4O2: [M+H]+ 195.0877, [M-H]- 193.0731
    let s = "Cn1cnc2c1c(=O)n(C)c(=O)n2C";
    assert_eq!(explained(s, 0, "POS", 195.0877), 1.0);
    assert_eq!(explained(s, 0, "NEG", 193.0731), 1.0);
}

#[test]
fn the_right_isomer_scores_higher() {
    // invented spectrum: aniline H+ (C6H8N+) and acetyl (C2H3O+)
    let peaks = [(94.0651, 100.0), (43.0178, 30.0)];
    let score = |s: &str| {
        let t = FragmentTree::new(s).unwrap();
        weigh(
            &peaks,
            &t.explain(2, "POS", &peaks.map(|p| p.0), Tolerance::default()),
        )
    };
    // acetanilide gives aniline H+ (94.0651) by one cut; phenylacetamide has no nitrogen on the ring
    assert!(score("CC(=O)Nc1ccccc1") > score("NC(=O)Cc1ccccc1"));
}

#[test]
fn a_structure_that_cannot_be_held_is_none_and_an_empty_spectrum_scores_zero() {
    assert!(FragmentTree::new(&"C".repeat(MAX_ATOMS + 1)).is_none());
    assert!(FragmentTree::new(&"C".repeat(MAX_ATOMS)).is_some());
    assert_eq!(weigh(&[], &[]), 0.0);
}

#[test]
fn the_shares_of_the_peaks_add_up_to_the_score() {
    let peaks = [(94.0651, 100.0), (43.0178, 30.0), (60.0, 5.0)];
    let q = [0.7, 0.2, 0.0];
    let parts = contributions(&peaks, &q);
    assert_eq!(parts.len(), 2);
    let sum: f64 = parts.iter().map(|p| p.1).sum();
    assert!((sum - weigh(&peaks, &q)).abs() < 1e-12);
}

/// The ion formula and the m/z of the fragment say the same thing, for both polarities.
#[test]
fn the_fragment_of_a_peak_has_a_formula_that_gives_its_mz() {
    // acetanilide: aniline H+ and acetyl; benzoic acid: [M-H]- and the phenyl anion
    for (smiles, pol, mz, formula) in [
        ("CC(=O)Nc1ccccc1", "POS", 94.0651, "C6H8N"),
        ("CC(=O)Nc1ccccc1", "POS", 43.0178, "C2H3O"),
        ("OC(=O)c1ccccc1", "NEG", 121.0295, "C7H5O2"),
        ("OC(=O)c1ccccc1", "NEG", 77.0397, "C6H5"),
    ] {
        let t = FragmentTree::new(smiles).unwrap();
        let f = t.fragments(2, pol, &[mz], Tolerance::default())[0].unwrap();
        let ion = t.ion_formula(&f, pol);
        assert_eq!(elements::fmt(&ion), formula);
        let z = if pol == "POS" { 1.0 } else { -1.0 };
        assert!((elements::mass(&ion) - z * elements::ELECTRON - f.mz).abs() < 1e-6);
    }
}

#[test]
fn an_ion_never_gives_away_hydrogens_it_does_not_have() {
    // CF3 holds no hydrogen: CF3- (68.9958) is an ion, the same piece less a proton (67.9880) is not
    let s = "FC(F)(F)c1ccccc1";
    assert!(explained(s, 1, "NEG", 68.9958) > 0.0);
    assert_eq!(explained(s, 1, "NEG", 67.9880), 0.0);
}
