//! Tests of `nominal_changes.rs` on an invented parent.

use super::*;

const P: &str = "C10H12F3NO2S";

#[test]
fn a_loss_is_a_part_of_the_atoms_of_the_parent() {
    // 18 Da: water, and nothing the parent lacks
    let c = changes(P, -18.0106).unwrap();
    assert_eq!(c.kind, "loss");
    assert!(c.formulas.contains(&"H2O".to_string()), "{c:?}");
    // every proposal is made of atoms the parent has, with nominal mass 18
    for f in &c.formulas {
        let f = parse_formula(f).unwrap();
        assert_eq!(nominal_mass(&f), 18.0);
        assert!(f
            .iter()
            .all(|(e, n)| *n <= count(&parse_formula(P).unwrap(), e)));
    }
}

#[test]
fn the_closest_mass_comes_first_and_the_total_counts_them_all() {
    let c = changes(P, -43.99).unwrap();
    assert_eq!(c.formulas[0], "CO2");
    assert!(c.total >= c.formulas.len());
    assert!(c.formulas.len() <= SHOWN);
}

#[test]
fn a_gain_is_made_of_the_elements_of_the_parent_and_oxygen() {
    let c = changes(P, 16.0).unwrap();
    assert_eq!(c.kind, "gain");
    assert_eq!(c.formulas[0], "O");
    let none = changes("C3H8", 16.0).unwrap();
    assert!(none.formulas.contains(&"O".to_string()));
}

#[test]
fn a_formula_that_cannot_be_a_molecule_is_not_proposed() {
    // 15 Da: H15 has too many hydrogens for its atoms
    let c = changes(P, -15.0).unwrap();
    assert!(c.formulas.iter().all(|f| f != "H15"), "{c:?}");
}

#[test]
fn a_difference_under_one_dalton_or_without_a_parent_has_no_proposal() {
    assert_eq!(changes(P, -0.4), None);
    assert_eq!(changes("", -18.0), None);
    assert_eq!(changes(P, -2000.0), None);
}
