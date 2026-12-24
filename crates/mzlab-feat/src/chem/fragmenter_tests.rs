//! The ion forms of a piece: masses worked out from the formula, and only losses the ion holds.

use super::*;

/// (form, formula, m/z rounded to 5 decimals) of the matches of `peaks` on every side of the cuts of `smiles`, or on the whole molecule.
fn found(smiles: &str, pol: &str, peaks: &[f64], whole: bool) -> Vec<(&'static str, String, f64)> {
    let sides: Vec<FragmentSide> = if whole {
        vec![whole_molecule(
            &Mol::parse(smiles).unwrap(),
            pol,
            peaks,
            2.0,
        )]
    } else {
        let f = fragment_molecule(smiles, pol, peaks, 2.0, 100).unwrap();
        f.bonds
            .into_iter()
            .flat_map(|b| [b.frag1, b.frag2])
            .flatten()
            .collect()
    };
    sides
        .into_iter()
        .flat_map(|s| s.matches)
        .map(|m| (m.var, m.formula, m.mz_th))
        .collect()
}

#[test]
fn a_radical_ion_has_one_electron_less_or_more_than_the_neutral() {
    // toluene C7H8 = 92.06260: M+. 92.06205, M-. 92.06315
    let r = ("radical", "C7H8".to_string());
    for (pol, mz) in [("POS", 92.06205), ("NEG", 92.06315)] {
        let v = found("Cc1ccccc1", pol, &[mz, 92.0626], true);
        assert_eq!(v, [(r.0, r.1.clone(), mz)], "{pol}");
    }
}

#[test]
fn a_piece_that_keeps_the_charge_is_a_cation() {
    // benzyl methyl ether: C7H7+ is the piece without the hydrogen that closes the cut, and no anion form is added
    let v = found("COCc1ccccc1", "POS", &[91.05423], false);
    assert!(v.contains(&("cation", "C7H7".into(), 91.05423)), "{v:?}");
    let v = found("COCc1ccccc1", "NEG", &[91.05423], false);
    assert!(v.is_empty(), "{v:?}");
}

#[test]
fn a_loss_is_tried_when_the_ion_holds_its_atoms() {
    // benzoate C7H5O2- loses CO2: C6H5- 77.03967
    let v = found("OC(=O)c1ccccc1", "NEG", &[77.03967], true);
    assert_eq!(v, [("-CO2", "C7H6O2-CO2".into(), 77.03967)]);
    let names = |f: &str, pol: &str| -> Vec<&str> {
        let f = elements::parse_formula(f).unwrap();
        variants(&f, pol, false).into_iter().map(|v| v.0).collect()
    };
    // one oxygen gives one water, no carbon no CO; Na is no nitrogen and Cl no carbon
    assert_eq!(names("C8H18O", "POS"), ["ion", "radical", "-H2O", "-CO"]);
    assert_eq!(names("HClO", "POS"), ["ion", "radical", "-H2O"]);
    assert_eq!(names("C2H3Na", "POS"), ["ion", "radical"]);
    // HCOO- has no hydrogens for a water
    assert_eq!(names("CH2O2", "NEG"), ["ion", "radical", "-CO", "-CO2"]);
    // no hydrogen, no deprotonated ion and none of its losses; protonation needs none
    assert_eq!(names("CCl4", "NEG"), ["radical"]);
    assert_eq!(names("CF2O", "NEG"), ["radical"]);
    assert_eq!(names("CF2O", "POS"), ["ion", "radical", "-CO"]);
}

#[test]
fn a_molecule_without_hydrogens_is_not_deprotonated() {
    // CCl4 = 151.87541: M-. 151.87596; one hydrogen less than that would be 150.86813
    let v = found("ClC(Cl)(Cl)Cl", "NEG", &[151.87596, 150.86813], true);
    assert_eq!(v, [("radical", "CCl4".into(), 151.87596)]);
}
