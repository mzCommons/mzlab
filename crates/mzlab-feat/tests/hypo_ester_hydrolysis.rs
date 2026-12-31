//! Ester hydrolysis in the rules (#10104): the mono-ester of a diester is a hypothesis, from the formula alone and from the structure, and the rules that need
//! an ester are not used for a parent that has none. The parent is an invented dimethacrylate, C12H18O5.

use std::path::{Path, PathBuf};

use mzlab_feat::chem::graph::Mol;
use mzlab_feat::hypo::*;

const DIESTER: &str = "C=C(C)C(=O)OCCOCCOC(=O)C(C)=C";
const FORMULA: &str = "C12H18O5";
/// The diester with one methacryloyl lost and a hydrogen back (the alcohol side).
const MONO: &str = "C8H14O4";

fn rules() -> Rules {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../TP_Mine/data/regole_tp_3.json");
    Rules::parse(&std::fs::read(file).unwrap()).unwrap()
}

fn run(parent: &str, groups: Option<&[String]>) -> Registry {
    let inp = Inputs {
        parent,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups,
    };
    generate(&rules(), &inp, &HypoParams::default()).unwrap()
}

fn of<'a>(r: &'a Registry, formula: &str) -> Option<&'a Hypothesis> {
    r.hyps.iter().find(|h| h.formula == formula && h.steps == 1)
}

#[test]
fn the_mono_ester_is_a_hypothesis_from_the_formula_alone() {
    let r = run(FORMULA, None);
    let h = of(&r, MONO).expect("the mono-ester is missing");
    assert_eq!(h.label, "ester_deacylation_methacryloyl_formula");
    assert_eq!((h.adduct, h.level), ("[M+H]+", 4));
}

#[test]
fn with_the_structure_the_rule_that_needs_an_ester_is_used_instead() {
    let groups: Vec<String> = Mol::parse(DIESTER)
        .unwrap()
        .groups()
        .iter()
        .map(|g| g.to_string())
        .collect();
    assert!(groups.iter().any(|g| g == "ester"), "{groups:?}");
    let r = run(FORMULA, Some(&groups));
    let h = of(&r, MONO).expect("the mono-ester is missing");
    assert_eq!(
        (h.label.as_str(), h.level),
        ("ester_deacylation_methacryloyl", 2)
    );
}

#[test]
fn a_parent_without_an_ester_gets_no_hydrolysis() {
    // an invented ether with the same formula
    let groups = vec!["ether".to_string(), "alcohol".to_string()];
    let r = run(FORMULA, Some(&groups));
    assert!(r.hyps.iter().all(|h| !h.label.starts_with("ester_")));
}

#[test]
fn a_methyl_ester_gives_its_acid_by_structure_only() {
    // methyl 3-hydroxybutanoate, C5H10O3: the acid is C4H8O3
    let groups = vec!["ester".to_string(), "alcohol".to_string()];
    let with = run("C5H10O3", Some(&groups));
    assert_eq!(
        of(&with, "C4H8O3").map(|h| h.label.as_str()),
        Some("ester_to_acid_methyl")
    );
    let without = run("C5H10O3", Some(&["alcohol".to_string()]));
    assert!(without.hyps.iter().all(|h| !h.label.starts_with("ester_")));
}
