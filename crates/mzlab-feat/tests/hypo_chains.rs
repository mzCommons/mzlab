//! A polymer as the parent of the products search (`hypo::chains`): the chains of an invented unit, the rules on each one, the limit on the total and the
//! isotope pattern of a chain that holds chlorine, also after it lost HCl. Invented unit, no real data.

use mzlab_core::composition::isotope_ratios;
use mzlab_core::elements;
use mzlab_core::json::parse;
use mzlab_feat::hypo::chains::{generate, Chain, PolymerSpec};
use mzlab_feat::hypo::{HypoParams, Registry, Rules};

const FILE: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

fn spec(ends: &str, loss: &str) -> PolymerSpec {
    PolymerSpec {
        name: "Polyx".into(),
        smiles: "*CC(Cl)*".into(),
        unit: String::new(),
        n: "3-8".into(),
        ends: ends.into(),
        loss: loss.into(),
    }
}

fn run(chains: &[Chain], p: &HypoParams) -> Registry {
    generate(&Rules::parse_profile(FILE, None).unwrap(), chains, p).unwrap()
}

fn m2(formula: &str) -> f64 {
    let f = elements::parse_formula(formula).unwrap();
    let v: Vec<(String, i64)> = f.into_iter().map(|(e, n)| (e, n as i64)).collect();
    isotope_ratios(&v).1
}

#[test]
fn the_chains_of_a_unit_with_two_pairs_of_ends() {
    let c = spec("H/OH; H/acid", "").chains().unwrap();
    // n 3 to 8, two pairs, no loss
    assert_eq!(c.len(), 12);
    let one = c.iter().find(|c| c.label == "Polyx n=4 (H, OH)").unwrap();
    // 4 x C2H3Cl, one end H and the other OH: C8H13Cl4OH is C8H14Cl4O
    assert_eq!(one.formula, "C8H14Cl4O");
}

#[test]
fn every_chain_and_its_products_are_hypotheses_named_by_chain_and_reaction() {
    let c = spec("H/OH", "").chains().unwrap();
    let r = run(&c, &HypoParams::default());
    let own = r
        .hyps
        .iter()
        .find(|h| h.label == "Polyx n=4 (H, OH)")
        .unwrap();
    assert_eq!(own.formula, "C8H14Cl4O");
    assert_eq!(own.steps, 0);
    // hydroxylation of the chain: one more O
    let product = r
        .hyps
        .iter()
        .find(|h| {
            h.formula == "C8H14Cl4O2" && h.label.starts_with("Polyx n=4 (H, OH) > hydroxylation")
        })
        .expect("the hydroxylated chain");
    assert_eq!(product.steps, 1);
    // each of the six lengths is there
    for n in 3..=8 {
        assert!(r
            .hyps
            .iter()
            .any(|h| h.label == format!("Polyx n={n} (H, OH)")));
    }
    let g = r.generations.as_ref().unwrap();
    assert_eq!((g.chains, g.chains_cut), (6, 0));
}

#[test]
fn a_chain_that_lost_hcl_keeps_the_pattern_of_the_chlorine_it_has_left() {
    let c = spec("H/OH", "HCl:2").chains().unwrap();
    let lost = c
        .iter()
        .find(|c| c.label == "Polyx n=6 (H, OH) \u{2212}2 HCl")
        .unwrap();
    assert_eq!(lost.formula, "C12H18Cl4O");
    let whole = c.iter().find(|c| c.label == "Polyx n=6 (H, OH)").unwrap();
    assert_eq!(whole.formula, "C12H20Cl6O");
    // a hand count: M+2/M of Clk is about k x 0.3196 plus the second-order terms, 13C adds little: six chlorines give about 1.95, four about 1.26
    assert!(
        (m2(&whole.formula) - 1.95).abs() < 0.12,
        "{}",
        m2(&whole.formula)
    );
    assert!(
        (m2(&lost.formula) - 1.30).abs() < 0.12,
        "{}",
        m2(&lost.formula)
    );
    // the formula filter keeps the products of a chain by the pattern of its own formula: the hydroxylated chain of n=6 stays
    let p = HypoParams {
        formula_filter: true,
        filter_steps: 1,
        max_steps: 1,
        ..HypoParams::default()
    };
    let r = run(&[lost.clone(), whole.clone()], &p);
    assert!(r.hyps.iter().any(|h| h.formula == "C12H18Cl4O2"));
    assert!(r.hyps.iter().any(|h| h.formula == "C12H20Cl6O2"));
    let f = r.filter.as_ref().unwrap();
    assert_eq!(f.m2_source, "chain_formula");
    assert!(f.kept > 0 && f.seen >= f.kept);
}

#[test]
fn the_same_formula_from_two_chains_is_one_hypothesis_with_both_ways() {
    // n=5 (H, H) and n=4 (H, H) plus a unit are the same: the shorter one grown by a unit is not made, but oxidation of two chains can meet
    let c = vec![
        Chain {
            label: "A".into(),
            formula: "C2H6".into(),
        },
        Chain {
            label: "B".into(),
            formula: "C2H4O".into(),
        },
    ];
    let r = run(&c, &HypoParams::default());
    let h = r.hyps.iter().find(|h| h.formula == "C2H4O2").unwrap();
    // B hydroxylated and A oxidised twice are the same formula: the second way is kept as an alternative
    assert!(
        h.label.starts_with("A > ") || h.label.starts_with("B > "),
        "{}",
        h.label
    );
    assert!(!h.alternatives.is_empty(), "{h:?}");
}

#[test]
fn a_usual_row_is_searched_whole_and_the_widest_one_is_cut_and_says_so() {
    let one = HypoParams {
        max_steps: 1,
        ..HypoParams::default()
    };
    let c = spec("H/OH; H/acid", "HCl").chains().unwrap();
    assert_eq!(c.len(), 6 * 2 * 4);
    let r = run(&c, &one);
    let g = r.generations.as_ref().unwrap();
    assert_eq!((g.chains as usize, g.chains_cut), (c.len(), 0));
    assert!(r.hyps.len() > c.len());
    // every pair of ends, up to 3 losses: 360 chains, more products than the limit
    let wide = spec("", "HCl").chains().unwrap();
    assert_eq!(wide.len(), 6 * 15 * 4);
    let r = run(&wide, &one);
    let v = parse(r.to_json().as_bytes()).unwrap();
    let block = v.get("generations").unwrap();
    assert_eq!(
        block.get("chains").unwrap().f64().unwrap() as usize,
        wide.len()
    );
    assert!(block.get("chains_cut").unwrap().f64().unwrap() > 0.0);
}

#[test]
fn the_total_limit_cuts_the_products_of_every_chain_alike_and_says_so() {
    // 2,500 chains share 5,000 products: two each, the fewest reactions first; the chains themselves stay
    let c: Vec<Chain> = (3..2503)
        .map(|n| Chain {
            label: format!("C{n}"),
            formula: format!("C{n}H{}", 2 * n + 2),
        })
        .collect();
    let r = run(&c, &HypoParams::default());
    let g = r.generations.as_ref().unwrap();
    assert!(g.chains_cut > 0);
    for h in r.hyps.iter().filter(|h| h.steps == 0) {
        assert!(h.label.starts_with('C'), "{}", h.label);
    }
    let own = r.hyps.iter().filter(|h| h.steps == 0).count();
    assert_eq!(own, c.len());
    assert!(r.hyps.len() <= own + 5_000);
    assert!(r.to_json().contains("\"chains_cut\":"));
}

#[test]
fn a_cell_that_cannot_be_read_stops_with_its_text() {
    let bad = PolymerSpec {
        n: "0".into(),
        ..spec("", "")
    };
    let e = bad.chains().unwrap_err();
    assert_eq!(e.key, "err.tp.polymer");
    let big = PolymerSpec {
        n: "1-500".into(),
        loss: "H2:100".into(),
        ..spec("", "")
    };
    assert_eq!(big.chains().unwrap_err().key, "err.tp.polymerLimit");
}
