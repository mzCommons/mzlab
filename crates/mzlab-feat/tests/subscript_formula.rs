//! Formulas and adducts typed with subscript counts read as the ones with ordinary digits in the readers of this crate that check the text themselves.

use mzlab_feat::parent_formula::neutral_formula;

#[test]
fn a_neutral_formula_reads_the_same() {
    let plain = neutral_formula("C10H12N2O3S").unwrap();
    assert_eq!(neutral_formula("C₁₀H₁₂N₂O₃S").unwrap(), plain);
    assert!(neutral_formula("₂H").is_err());
}

#[cfg(feature = "attributio")]
#[test]
fn an_adduct_and_a_formula_of_a_library_read_the_same() {
    use mzlab_feat::attributio::review::adduct::{adduct_key, formula_mass};
    assert_eq!(formula_mass("C₁₀H₁₂N₂O₃S"), formula_mass("C10H12N2O3S"));
    assert!(adduct_key("[M+NH₄]+").is_some());
    assert_eq!(adduct_key("[M+NH₄]+"), adduct_key("[M+NH4]+"));
}
