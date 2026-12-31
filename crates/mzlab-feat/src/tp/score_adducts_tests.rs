//! A parent that ionises mostly as sodium adduct: its products are read as the ions of the adducts the parent shows (#10103). Invented formulas and areas.

use super::adducts::under_other_adducts;
use super::*;
use crate::hypo::{Hypothesis, SRC_RULE};
use crate::tp::{ST_CONTROL, ST_PARENT};
use mzlab_core::elements::{ion_mz, mass};

const PARENT: &str = "C14H18N2O3S";
const PRODUCT: &str = "C14H18N2O4S";

fn mz(f: &str, adduct: &str) -> f64 {
    ion_mz(mass(&parse_formula(f).unwrap()), adduct).unwrap()
}

/// A table of one file; each row an ion at the retention time given, with its area.
fn table(rows: &[(&str, &str, f64, f64)]) -> Aligned {
    Aligned {
        n_files: 1,
        mz: rows.iter().map(|r| mz(r.0, r.1)).collect(),
        rt: rows.iter().map(|r| r.2).collect(),
        area: rows.iter().map(|r| r.3).collect(),
        state: vec![crate::aligned::CELL_DETECTED; rows.len()],
        ..Aligned::default()
    }
}

fn block(status: &[u8]) -> TpBlock {
    TpBlock {
        status: status.to_vec(),
        notes: vec![0; status.len()],
        via: vec![0; status.len()],
        kinship: vec![0; status.len()],
        ..TpBlock::default()
    }
}

/// The rule hypothesis of the product (a row under another adduct is tested against the hypotheses only).
fn rank(t: &Aligned, b: &mut TpBlock) {
    let hyps = [rule_hyp()];
    let pieces = vec![vec![PARENT.to_string()]];
    let spectra = |_: usize| None;
    let none = vec![None; t.len()];
    b.rank(&Rank {
        aligned: t,
        hyps: &hyps,
        formula: PARENT,
        mz: mz(PARENT, "[M+H]+"),
        spec: None,
        polarity: 1,
        pieces: &pieces,
        spectra: &spectra,
        m1: &none,
        min_score: -2.0,
        family: &[],
    });
}

/// Parent row first (mostly sodium), then its sodium ion, then the product ions given.
fn series(product: &[(&str, f64)]) -> (Aligned, TpBlock) {
    let mut rows = vec![(PARENT, "[M+H]+", 5.0, 2e6), (PARENT, "[M+Na]+", 5.0, 1e7)];
    rows.extend(product.iter().map(|(a, area)| (PRODUCT, *a, 3.0, *area)));
    let mut status = vec![ST_PARENT, ST_CONTROL];
    status.extend(product.iter().map(|_| ST_UNEXPLAINED));
    let t = table(&rows);
    let mut b = block(&status);
    rank(&t, &mut b);
    (t, b)
}

#[test]
fn a_product_seen_only_as_sodium_adduct_is_a_product_when_the_parent_shows_sodium() {
    let (_, b) = series(&[("[M+Na]+", 4e6)]);
    assert_eq!(b.status[2], ST_TP);
    assert_eq!(b.via[2], VIA_FORMULA);
    let best = &b.fit_of(2)[0];
    assert_eq!(best.neutral_formula, PRODUCT);
    assert_eq!(
        best.ranked.as_ref().unwrap().adduct.as_deref(),
        Some("[M+Na]+")
    );
    assert!(best.ion_formula.contains("Na"), "{}", best.ion_formula);
}

#[test]
fn the_same_row_is_not_read_as_sodium_when_the_parent_shows_only_the_plain_ion() {
    let mut rows = vec![(PARENT, "[M+H]+", 5.0, 2e6)];
    rows.push((PRODUCT, "[M+Na]+", 3.0, 4e6));
    let t = table(&rows);
    let mut b = block(&[ST_PARENT, ST_UNEXPLAINED]);
    rank(&t, &mut b);
    assert_eq!(b.status[1], ST_UNEXPLAINED);
    assert!(b
        .fit_of(1)
        .iter()
        .all(|c| c.ranked.as_ref().unwrap().adduct.is_none()));
}

#[test]
fn an_adduct_row_at_another_time_or_too_weak_is_not_an_adduct_of_the_parent() {
    // sodium row of the parent 1 minute away, and an ammonium row at 1% of the strongest ion of the parent at its time
    let rows = [
        (PARENT, "[M+H]+", 5.0, 2e6),
        (PARENT, "[M+Na]+", 6.0, 1e7),
        (PARENT, "[M+NH4]+", 5.0, 2e4),
        (PRODUCT, "[M+Na]+", 3.0, 4e6),
        (PRODUCT, "[M+NH4]+", 3.5, 4e6),
    ];
    let t = table(&rows);
    let mut b = block(&[
        ST_PARENT,
        ST_CONTROL,
        ST_CONTROL,
        ST_UNEXPLAINED,
        ST_UNEXPLAINED,
    ]);
    rank(&t, &mut b);
    assert_eq!(b.status[3..], [ST_UNEXPLAINED, ST_UNEXPLAINED]);
}

#[test]
fn one_compound_seen_as_two_adducts_is_one_product_the_strongest_row() {
    let (_, b) = series(&[("[M+H]+", 1e6), ("[M+Na]+", 4e6)]);
    assert_eq!(b.status[2], ST_UNEXPLAINED, "the weaker row is merged");
    assert_eq!(b.status[3], ST_TP);
    // the merged row keeps its formula and its adduct as evidence
    assert_eq!(b.fit_of(2)[0].neutral_formula, PRODUCT);
}

#[test]
fn the_plain_ion_is_read_as_before_and_carries_no_adduct_key() {
    let (_, b) = series(&[("[M+H]+", 4e6)]);
    assert_eq!(b.status[2], ST_TP);
    assert_eq!(b.fit_of(2)[0].ranked.as_ref().unwrap().adduct, None);
    let mut o = mzlab_core::json::Out::default();
    super::super::candidates::candidates_json(&mut o, b.fit_of(2));
    assert!(!o.0.contains("adduct"), "{}", o.0);
}

#[test]
fn the_reading_under_the_first_adduct_keeps_its_score_when_the_parent_shows_more() {
    // the same plain-ion product row, once with a parent that shows sodium and once with a parent that shows only the plain ion: the same score
    let (_, two) = series(&[("[M+H]+", 4e6)]);
    let t = table(&[(PARENT, "[M+H]+", 5.0, 2e6), (PRODUCT, "[M+H]+", 3.0, 4e6)]);
    let mut one = block(&[ST_PARENT, ST_UNEXPLAINED]);
    rank(&t, &mut one);
    let (s2, s1) = (two.score_of(2).unwrap(), one.score_of(1).unwrap());
    assert!((s1 - s2).abs() < 1e-9, "one adduct {s1}, two adducts {s2}");
}

fn rule_hyp() -> Hypothesis {
    Hypothesis {
        id: 1,
        sources: SRC_RULE,
        label: "invented".into(),
        formula: PRODUCT.into(),
        neutral: mass(&parse_formula(PRODUCT).unwrap()),
        mz: mz(PRODUCT, "[M+H]+"),
        adduct: "[M+H]+",
        polarity: 1,
        steps: 1,
        level: 0,
        dir: crate::hypo::Dir::Free,
        rt_ref: None,
        alternatives: Vec::new(),
        provenance: String::new(),
        smiles: String::new(),
    }
}

#[test]
fn a_rule_hypothesis_is_also_looked_for_at_the_adducts_the_parent_shows() {
    let (t, _) = series(&[("[M+Na]+", 4e6)]);
    let more = under_other_adducts(&[rule_hyp()], &t, (0, mz(PARENT, "[M+H]+")), 0.3);
    assert_eq!(more.len(), 1);
    assert_eq!(more[0].adduct, "[M+Na]+");
    assert!((more[0].mz - mz(PRODUCT, "[M+Na]+")).abs() < 1e-6);
    // a parent that shows only the plain ion adds nothing
    let t = table(&[(PARENT, "[M+H]+", 5.0, 2e6)]);
    assert!(under_other_adducts(&[rule_hyp()], &t, (0, mz(PARENT, "[M+H]+")), 0.3).is_empty());
}

#[test]
fn a_row_under_another_adduct_is_tested_against_the_hypotheses_only() {
    // an ion at the sodium mass of a formula no hypothesis proposes is not read as a formula of the parent
    let rows = [
        (PARENT, "[M+H]+", 5.0, 2e6),
        (PARENT, "[M+Na]+", 5.0, 1e7),
        ("C14H18N2O5S", "[M+Na]+", 3.0, 4e6),
    ];
    let t = table(&rows);
    let mut b = block(&[ST_PARENT, ST_CONTROL, ST_UNEXPLAINED]);
    rank(&t, &mut b);
    assert!(b
        .fit_of(2)
        .iter()
        .all(|c| c.neutral_formula != "C14H18N2O5S"));
    assert_eq!(b.status[2], ST_UNEXPLAINED);
}

#[test]
fn a_registry_read_back_from_the_stored_state_gives_the_same_adducts() {
    // the stored state keeps no adduct name: the hypotheses of a run under a budget or in the .wasm have an empty one
    let (t, _) = series(&[("[M+Na]+", 4e6)]);
    let named = under_other_adducts(&[rule_hyp()], &t, (0, mz(PARENT, "[M+H]+")), 0.3);
    let unnamed = Hypothesis {
        adduct: "",
        ..rule_hyp()
    };
    assert_eq!(super::adducts::adduct_of(&unnamed), "[M+H]+");
    let again = under_other_adducts(&[unnamed], &t, (0, mz(PARENT, "[M+H]+")), 0.3);
    assert_eq!(named.len(), again.len());
    assert_eq!(named[0].adduct, again[0].adduct);
    assert_eq!(named[0].mz, again[0].mz);
}
