//! The plausibility factor of the score: what it costs and what it leaves alone.
use super::{applied, plausibility};
use crate::composition::{compose, Opts};
use crate::formula_any::parse_formula_any;
use crate::json::parse;

fn of(formula: &str) -> f64 {
    let atoms = parse_formula_any(formula).unwrap().into_iter();
    let counts: Vec<(String, i64)> = atoms.map(|(e, n)| (e, n as i64)).collect();
    plausibility(&counts).0
}

fn both(formula: &str) -> (f64, f64) {
    let atoms = parse_formula_any(formula).unwrap().into_iter();
    let counts: Vec<(String, i64)> = atoms.map(|(e, n)| (e, n as i64)).collect();
    plausibility(&counts)
}

#[test]
fn usual_molecules_pay_little_and_fluorocarbons_nothing() {
    for f in ["C8H10N4O2", "C12H22O11", "C8HF15O2", "C8HF17O3S"] {
        assert!(of(f) > 0.85, "{f}: {}", of(f));
    }
    // one chlorine, one sulfur: 10 % each
    assert!((of("C12H9ClS") - (-0.2_f64).exp()).abs() < 1e-12);
    // few carbons under many rare atoms
    assert!(of("C5H14F5N7O2S2") < 0.3);
}

#[test]
fn the_score_is_lowered_and_no_candidate_is_dropped() {
    // [M+H]+ of C10H13N5O4, with its own peak as the isotope pattern
    let o = Opts {
        obs: vec![(268.104_03, 100.0), (269.106_5, 12.0)],
        ..Opts::default()
    };
    let v = parse(compose(268.104_03, &o).unwrap().as_bytes()).unwrap();
    let rows = v.get("results").unwrap().arr();
    assert_eq!(rows[0].get("neutral").unwrap().str(), Some("C10H13N5O4"));
    for r in rows {
        let score = r.get("score").unwrap();
        let p = score.get("plausibility").unwrap().f64().unwrap();
        assert!(p > 0.0 && p <= 1.0);
        assert!(score.get("total").unwrap().f64().unwrap() <= p + 1e-4);
    }
}

#[test]
fn a_clearly_better_fit_is_not_lost_to_fluorine_alone() {
    // six F and more H than F: the count costs almost half of the score, but 0.12 points at most
    let usual = both("C17H20F6N2O3");
    assert!(usual.0 < 0.56 && usual.1 > 0.99, "{usual:?}");
    for fit in [0.6, 0.8, 1.0] {
        let total = fit * applied(usual, fit);
        assert!((total - fit * usual.1 + 0.12).abs() < 1e-12, "{total}");
    }
    // a poor fit keeps the plain factor, which takes less than 0.12 off
    assert!((applied(usual, 0.2) - usual.0).abs() < 1e-12);
    // one or two F: the plain factor
    let two = both("C13H9F2NO");
    assert!(two.0 == two.1 && (applied(two, 0.9) - two.0).abs() < 1e-12);
    assert!((applied(usual, 0.0) - usual.0).abs() < 1e-12);
}
