//! Unit tests of `pfas`: formulas read by symbol, mass defect per carbon, fragments and losses with their ppm error.

use super::*;

const TOL: Tol = Tol {
    ppm: 5.0,
    da: 0.002,
};

#[test]
fn formulas_are_read_by_symbol() {
    assert_eq!(
        (
            atoms("C8F15O2", "C"),
            atoms("C8F15O2", "F"),
            atoms("F3Cl2", "C")
        ),
        (8, 15, 0)
    );
    assert_eq!(atoms("CF3", "C"), 1);
}

fn cand(formula: &str, ppm: f64, rdb: f64) -> Candidate {
    Candidate {
        formula: formula.to_string(),
        ppm,
        rdb,
    }
}

#[test]
fn the_formula_needs_fluorine_a_small_error_and_few_double_bonds() {
    let picked = |r: &[Candidate], tol| pick_formula(r, 3, tol).map(|(c, n)| (c.formula, n));
    // no fluorine: never a candidate, whatever its error
    let r = [cand("C24HN2O4S", -0.1, 25.5), cand("C8F15O2", 0.3, 1.5)];
    assert_eq!(picked(&r, 3.0), Some(("C8F15O2".to_string(), 1)));
    assert_eq!(picked(&r[..1], 3.0), None);
    // the saturated chain wins over a more exact mass that needs seven double bonds
    let r = [cand("C13F13O4S", -0.4, 7.5), cand("C8F17O3S", 1.4, 0.5)];
    assert_eq!(picked(&r, 3.0), Some(("C8F17O3S".to_string(), 2)));
    // an aromatic ring keeps its formula when the saturated one is too far
    let r = [cand("C7H4F3O", 0.2, 4.5), cand("C4H5F4O2", 2.8, 0.5)];
    assert_eq!(picked(&r, 3.0), Some(("C7H4F3O".to_string(), 2)));
    // the same cost: the first; without a tolerance nothing divides by zero
    let r = [cand("C5F9O2", 0.5, 1.5), cand("C5F9O3", -0.5, 1.5)];
    assert_eq!(picked(&r, 0.0), Some(("C5F9O2".to_string(), 2)));
}

#[test]
fn mass_defect_per_carbon() {
    let (mc, d, md) = mdc(412.9664, 8).unwrap();
    assert!(
        (mc - 51.6208).abs() < 1e-3 && (d - md / 8.0).abs() < 1e-12 && (md + 0.0336).abs() < 1e-6
    );
    assert!(mdc(412.9664, 0).is_none());
}

fn anion(n: u32) -> f64 {
    f64::from(n) * 12.0 + f64::from(2 * n + 1) * 18.99840316273 + ELECTRON
}

#[test]
fn fragments_and_losses_are_counted_with_their_error() {
    let mz = [anion(1), anion(2), anion(3), anion(4), 368.97657, 250.1234];
    let y = [30.0, 40.0, 100.0, 60.0, 80.0, 90.0];
    let ev = search(&mz, &y, 412.9664, 1, -1, TOL, 1.0);
    let ids: Vec<&str> = ev.frags.iter().map(|h| h.id).collect();
    // the product of the CO2 loss is also the C7F15- fragment
    assert_eq!(ids, ["CF3", "C2F5", "C3F7", "C4F9", "C7F15"]);
    assert_eq!(ev.losses.iter().map(|h| h.id).collect::<Vec<_>>(), ["CO2"]);
    assert!(ev.frags.iter().all(|h| h.ppm.abs() < 0.1) && ev.losses[0].ppm.abs() < 2.0);
    assert_eq!((ev.cf2, ev.n()), (3, 7));
    // an unrelated spectrum has no evidence, and the polarity counts
    let other = search(
        &[101.0233, 155.5, 210.7, 288.1],
        &[100.0, 40.0, 30.0, 20.0],
        412.9664,
        1,
        -1,
        TOL,
        1.0,
    );
    assert_eq!(other.n(), 0);
    // a short cation is far in ppm from the anion of the same formula (a long one is not)
    let exact = Tol { ppm: 5.0, da: 0.0 };
    assert!(search(&mz[..3], &y[..3], 412.9664, 1, 1, exact, 1.0)
        .frags
        .is_empty());
    // a peak under min_rel is not searched
    let weak = [0.5, 0.5, 0.5, 0.5, 100.0, 90.0];
    let ev = search(&mz, &weak, 412.9664, 1, -1, TOL, 1.0);
    let ids: Vec<&str> = ev.frags.iter().map(|h| h.id).collect();
    assert_eq!(ids, ["C7F15"]);
}

/// Invented spectra with the error an Orbitrap has at low m/z: about 1 mDa, over 10 ppm for SO3-.
#[test]
fn a_low_mass_fragment_and_a_long_chain_are_found() {
    let ids = |mz: &[f64], prec: f64, tol: Tol| -> Vec<&str> {
        let y = vec![100.0; mz.len()];
        let ev = search(mz, &y, prec, 1, -1, tol, 1.0);
        ev.frags.iter().map(|h| h.id).collect()
    };
    let sulfonate = [79.956_1, 98.954_6];
    assert_eq!(ids(&sulfonate, 298.943, TOL), ["FSO3", "SO3"]);
    assert!(ids(&sulfonate, 298.943, Tol { ppm: 5.0, da: 0.0 }).is_empty());
    let chain = [anion(2) - 0.001, anion(5) + 0.000_2];
    assert_eq!(ids(&chain, 312.972_8, TOL), ["C2F5", "C5F11"]);
    // 3 mDa is another ion
    assert!(ids(&[anion(5) + 0.003], 312.972_8, TOL).is_empty());
    // a fragment heavier than its ion comes from another one of a wide window, unless the ion has two charges
    assert!(ids(&[anion(5)], 200.0, TOL).is_empty());
    assert_eq!(
        search(&[anion(5)], &[100.0], 200.0, 2, -1, TOL, 1.0)
            .frags
            .len(),
        1
    );
}
