//! The plausibility factor of the score: what it costs and what it leaves alone.
use super::plausibility;
use crate::composition::{compose, Opts};
use crate::formula_any::parse_formula_any;
use crate::json::parse;

fn of(formula: &str) -> f64 {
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
