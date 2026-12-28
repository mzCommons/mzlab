//! Tests of `balance.rs` on invented formulas.

use super::*;

const P: &str = "C12H17N3O3S";

fn of(f: &str) -> (&'static str, String, String, i64, Vec<String>) {
    let b = balance(f, P).unwrap();
    (b.kind, b.lost, b.gained, b.hydrogen, b.new_elements)
}

#[test]
fn a_loss_keeps_the_hydrogen_transfer_apart() {
    // the same heavy atoms leave with or without the hydrogen that moves
    let (a, b) = (of("C9H11N3O3S"), of("C9H13N3O3S"));
    assert_eq!(
        (a.0, a.1.as_str(), a.2.as_str(), a.3),
        ("loss", "C3", "", -6)
    );
    assert_eq!(
        (b.0, b.1.as_str(), b.2.as_str(), b.3),
        ("loss", "C3", "", -4)
    );
}

#[test]
fn oxidation_is_a_gain_of_an_element_the_parent_has() {
    let o = of("C12H17N3O4S");
    assert_eq!((o.0, o.2.as_str(), o.3), ("gain", "O", 0));
    assert!(o.4.is_empty());
}

#[test]
fn an_element_the_parent_does_not_have_is_named() {
    let cl = of("C12H16ClN3O3S");
    assert_eq!((cl.0, cl.2.as_str(), cl.3), ("gain", "Cl", -1));
    assert_eq!(cl.4, ["Cl"]);
    assert_eq!(of("C10H12BrN3O3S").4, ["Br"]);
}

#[test]
fn isomers_hydrogen_changes_and_exchanges() {
    assert_eq!(of(P).0, "isomer");
    assert_eq!((of("C12H15N3O3S").0, of("C12H15N3O3S").3), ("hydrogen", -2));
    let x = of("C10H14N3O6S");
    assert_eq!((x.0, x.1.as_str(), x.2.as_str()), ("exchange", "C2", "O3"));
}

#[test]
fn nominal_isobars_have_different_balances() {
    // CO and C2H4 weigh 28 both: one mass difference, two balances
    let (co, ethene) = (of("C11H17N3O2S"), of("C10H13N3O3S"));
    assert_eq!((co.1.as_str(), co.3), ("CO", 0));
    assert_eq!((ethene.1.as_str(), ethene.3), ("C2", -4));
}

#[test]
fn a_missing_or_unreadable_formula_has_no_balance() {
    assert_eq!(balance("", P), None);
    assert_eq!(balance("C12H17N3O3S", ""), None);
    assert_eq!(balance("not a formula", P), None);
}
