//! The partner of a labelled ion on invented tables: distance, RT, areas and carbons.

use super::*;

/// The m/z of the invented acid C8HF15O2 as [M-H]-.
const ACID: f64 = 412.966_4;

fn table(areas: bool, rows: &[(f64, f64, f64)]) -> Table {
    Table {
        id: 0,
        mz: 1,
        rt: 2,
        edges: None,
        charge: None,
        areas: if areas { vec![("s".into(), 3)] } else { vec![] },
        rows: rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                vec![
                    i.to_string(),
                    r.0.to_string(),
                    r.1.to_string(),
                    r.2.to_string(),
                ]
            })
            .collect(),
        ions: Vec::new(),
    }
}

/// How many 13C the second row has over the first.
fn n(areas: bool, heavy: (f64, f64, f64)) -> Option<u32> {
    let t = table(areas, &[(ACID, 5.0, 1e6), heavy]);
    let f = |_: f64| Some("C8F15O2".to_string());
    Partners::new(&t)
        .native((1, heavy.0, heavy.1), 3.0, &f)
        .map(|x| x.n)
}

#[test]
fn the_partner_is_a_whole_number_of_13c_lighter_at_the_same_rt() {
    let at = |k: f64| ACID + k * step();
    assert_eq!(n(true, (at(4.0), 5.02, 1e6)), Some(4));
    assert_eq!(n(true, (at(8.0), 5.0, 1e6)), Some(8));
    // more 13C than the carbons of the formula, another RT, another distance
    assert_eq!(n(true, (at(9.0), 5.0, 1e6)), None);
    assert_eq!(n(true, (at(4.0), 5.3, 1e6)), None);
    assert_eq!(n(true, (at(4.0) + 0.004, 5.0, 1e6)), None);
    // the M+1 of any ion is no label
    assert_eq!(n(true, (at(1.0), 5.0, 1e6)), None);
}

#[test]
fn a_natural_isotope_is_no_labelled_standard() {
    let two = ACID + 2.0 * step();
    // 13C2 of eight carbons is 0.33 % of the lightest ion
    assert!((natural(8, 2) - 0.003_275).abs() < 1e-5);
    assert_eq!(n(true, (two, 5.0, 3.3e3)), None);
    assert_eq!(n(true, (two, 5.0, 5e4)), Some(2));
    // without areas the two are not told apart; three 13C are never seen as a natural isotope
    assert_eq!(n(false, (two, 5.0, 0.0)), None);
    assert_eq!(n(false, (ACID + 3.0 * step(), 5.0, 0.0)), Some(3));
}

#[test]
fn the_label_is_written_in_the_formula() {
    for (f, n, want) in [
        ("C8F15O2", 4, "[13C]4C4F15O2"),
        ("C8F15O2", 8, "[13C]8F15O2"),
        ("C4F9O3S", 3, "[13C]3CF9O3S"),
    ] {
        assert_eq!(labelled_formula(f, n), want);
    }
}

#[test]
fn of_two_labels_the_partner_is_the_unlabelled_compound() {
    let at = |k: f64| ACID + k * step();
    // the 13C4 is nearer to a whole number of 13C from the 13C8 than the unlabelled acid is
    let t = table(
        true,
        &[
            (ACID + 0.0005, 5.0, 1e6),
            (at(4.0), 5.0, 1e6),
            (at(8.0), 5.0, 1e6),
        ],
    );
    let f = |_: f64| Some("C8F15O2".to_string());
    let x = Partners::new(&t).native((2, at(8.0), 5.0), 3.0, &f);
    assert_eq!(x.map(|x| (x.row, x.n)), Some((0, 8)));
}

#[test]
fn a_labelled_row_is_never_given_as_the_unlabelled_compound() {
    let at = |k: f64| ACID + k * step();
    // the RT drifts: the last row meets only the middle one, which is itself the 13C4 of the first
    let rows = [(ACID, 5.0, 1e6), (at(4.0), 5.09, 1e6), (at(8.0), 5.18, 1e6)];
    let t = table(true, &rows);
    let f = |_: f64| Some("C8F15O2".to_string());
    let native = |i: usize| {
        let x = Partners::new(&t).native((i, rows[i].0, rows[i].1), 3.0, &f);
        x.map(|x| (x.row, x.n))
    };
    assert_eq!(
        [native(0), native(1), native(2)],
        [None, Some((0, 4)), None]
    );
}

#[test]
fn non_hill_and_zero_label_formulas_do_not_duplicate_carbons() {
    for (f, n, want) in [
        ("HC8F15O2", 4, "[13C]4C4HF15O2"),
        ("FC8F14O2", 4, "[13C]4C4FF14O2"),
        ("H2O", 0, "H2O"),
        ("H2O", 2, "H2O"),
        ("C8F15O2", 0, "C8F15O2"),
    ] {
        assert_eq!(labelled_formula(f, n), want, "f={f} n={n}");
    }
}

#[test]
fn a_long_13c_spaced_ladder_bounds_formula_callbacks() {
    let rows: Vec<(f64, f64, f64)> = (0..20)
        .map(|i| (ACID + (i as f64) * 2.0 * step(), 5.0, 1e6))
        .collect();
    let t = table(true, &rows);
    let calls = std::cell::Cell::new(0usize);
    let f = |_: f64| {
        calls.set(calls.get() + 1);
        Some("C8F15O2".to_string())
    };
    let last = rows.len() - 1;
    let _ = Partners::new(&t).native((last, rows[last].0, rows[last].1), 3.0, &f);
    assert!(
        calls.get() <= rows.len(),
        "expected at most {} formula callbacks, got {}",
        rows.len(),
        calls.get()
    );
}
