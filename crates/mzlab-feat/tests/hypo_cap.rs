//! The cap of a generation (`max_per_generation`): what it keeps depends on the level, the steps and the net change, never on the names of the rules (#10032).
//! The parent is the progenitor C13H24N4O3S given as a formula only.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mzlab_feat::hypo::*;

const FORMULA: &str = "C13H24N4O3S";
const PROFILE: &str = "metabolism_I_II";

fn file() -> Vec<u8> {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read(root.join("TP_Mine/data/regole_tp_3.json")).unwrap()
}

fn kept(rules: &Rules, cap: usize, steps: u8) -> (BTreeSet<String>, Vec<(u8, u32, u32)>) {
    let inp = Inputs {
        parent: FORMULA,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    };
    let p = HypoParams {
        max_steps: steps,
        max_per_generation: cap,
        generation_log: true,
        ..HypoParams::default()
    };
    let reg = generate(rules, &inp, &p).unwrap();
    let counts = reg
        .generations
        .as_ref()
        .map(|g| {
            g.counts
                .iter()
                .map(|c| (c.generation, c.formed, c.cut))
                .collect()
        })
        .unwrap_or_default();
    (reg.hyps.iter().map(|h| h.formula.clone()).collect(), counts)
}

/// The same rules with every id renamed so that the alphabetical order of the labels is the reverse one.
fn renamed(text: &[u8]) -> Vec<u8> {
    let rules = Rules::parse_profile(text, Some(PROFILE)).unwrap();
    let mut s = String::from_utf8(text.to_vec()).unwrap();
    let n = rules.rules.len();
    for (i, r) in rules.rules.iter().enumerate() {
        s = s.replace(
            &format!("\"id\": \"{}\"", r.id),
            &format!("\"id\": \"r{:03}_{}\"", n - i, r.id),
        );
    }
    s.into_bytes()
}

#[test]
fn a_cut_generation_keeps_the_same_formulas_whatever_the_rules_are_called() {
    let text = file();
    let a = Rules::parse_profile(&text, Some(PROFILE)).unwrap();
    let b = Rules::parse_profile(&renamed(&text), Some(PROFILE)).unwrap();
    assert_ne!(a.rules[0].id, b.rules[0].id);
    let (fa, ca) = kept(&a, 100, 2);
    let (fb, cb) = kept(&b, 100, 2);
    // the cap does cut the second generation here, so the order is what chooses
    assert!(ca.iter().any(|c| c.2 > 0), "{ca:?}");
    assert_eq!(ca, cb);
    assert_eq!(fa, fb);
}

#[test]
fn a_larger_cap_keeps_every_formula_a_smaller_one_kept() {
    let rules = Rules::parse_profile(&file(), Some(PROFILE)).unwrap();
    let (f100, _) = kept(&rules, 100, 2);
    let (f200, _) = kept(&rules, 200, 2);
    let (all, counts) = kept(&rules, 0, 2);
    assert!(f100.is_subset(&f200), "the order is a prefix order");
    assert!(f200.is_subset(&all));
    assert!(f100.len() < f200.len() && f200.len() < all.len());
    assert!(counts.iter().all(|c| c.2 == 0));
}

#[test]
fn a_generation_the_cap_does_not_cut_is_the_same_with_or_without_it() {
    let rules = Rules::parse_profile(&file(), Some(PROFILE)).unwrap();
    // one generation of this profile forms fewer formulas than the cap
    let (one, counts) = kept(&rules, 100, 1);
    assert_eq!(counts.iter().map(|c| c.2).sum::<u32>(), 0);
    assert_eq!(one, kept(&rules, 0, 1).0);
}
