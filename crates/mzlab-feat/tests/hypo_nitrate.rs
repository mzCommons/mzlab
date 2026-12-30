//! The profile `nitrate_photolysis` of `regole_tp/3`: one product per reaction, right formula and name, with and without the structure. Invented parents.

use mzlab_feat::chem::graph::Mol;
use mzlab_feat::hypo::*;

const FILE: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
const NEW: &str = "nitrate_photolysis";

fn run(profile: Option<&str>, formula: &str, smiles: &str, polarity: i8) -> Registry {
    let rules = Rules::parse_profile(FILE, profile).unwrap();
    let groups: Option<Vec<String>> = (!smiles.is_empty()).then(|| {
        let m = Mol::parse(smiles).unwrap();
        m.groups().iter().map(|g| g.to_string()).collect()
    });
    let inp = Inputs {
        parent: formula,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: groups.as_deref(),
    };
    let p = HypoParams {
        polarity,
        ..HypoParams::default()
    };
    generate(&rules, &inp, &p).unwrap()
}

/// Every name the registry gives to a one-step or two-step product of this formula.
fn names(r: &Registry, formula: &str) -> Vec<String> {
    let mut out = vec![];
    for h in r.hyps.iter().filter(|h| h.formula == formula) {
        out.push(h.label.clone());
        out.extend(h.alternatives.iter().cloned());
    }
    out
}

fn has(r: &Registry, formula: &str, rule: &str) -> bool {
    names(r, formula)
        .iter()
        .any(|n| n == rule || n.ends_with(&format!("({rule})")))
}

#[test]
fn each_reaction_gives_its_formula_in_both_polarities() {
    // 4-(3-chlorobutyl)phenol: a phenol, an arene, an sp3 chain and a chlorine that can leave as HCl
    let (f, s) = ("C10H13ClO", "Oc1ccc(CCC(C)Cl)cc1");
    for polarity in [1, -1] {
        let r = run(Some(NEW), f, s, polarity);
        for (formula, rule) in [
            ("C10H12ClNO3", "phenol_nitration"),
            ("C10H12ClNO3", "aromatic_nitration"),
            ("C10H12ClNO3", "nitration"),
            ("C10H12ClNO3", "nitrite_ester"),
            ("C10H12ClNO2", "phenol_nitrosation"),
            ("C10H12ClNO2", "nitrosation_at_carbon"),
            ("C10H12ClNO4", "nitrate_ester"),
            ("C10H12O", "dehydrochlorination"),
        ] {
            assert!(has(&r, formula, rule), "{rule}: {:?}", names(&r, formula));
        }
        let ion = if polarity > 0 { "[M+H]+" } else { "[M-H]-" };
        assert!(r.hyps.iter().all(|h| h.adduct == ion));
    }
}

#[test]
fn a_reaction_that_needs_a_group_waits_for_it() {
    // an alkane chloride has no arene; an aryl chloride cannot lose HCl
    let chain = run(Some(NEW), "C7H13Cl3", "CC(Cl)CC(Cl)CC(Cl)C", 1);
    assert!(has(&chain, "C7H12Cl3NO2", "nitration"));
    assert!(!has(&chain, "C7H12Cl3NO2", "aromatic_nitration"));
    assert!(!has(&chain, "C7H12Cl3NO2", "nitrate_ester_of_alcohol"));
    assert!(has(&chain, "C7H12Cl2", "dehydrochlorination"));
    assert!(has(
        &chain,
        "C7H11Cl",
        "dehydrochlorination+dehydrochlorination"
    ));
    let aryl = run(Some(NEW), "C7H7Cl", "Cc1ccc(Cl)cc1", 1);
    assert!(names(&aryl, "C7H6")
        .iter()
        .all(|n| !n.contains("dehydrochlorin") && !n.contains("hydrogen_chloride")));
    let alcohol = run(Some(NEW), "C6H14O", "CCCCCCO", 1);
    assert!(has(&alcohol, "C6H13NO3", "nitrate_ester_of_alcohol"));
}

#[test]
fn without_the_structure_the_loss_of_hcl_is_a_generic_reaction() {
    let r = run(Some(NEW), "C7H13Cl3", "", 1);
    let h = r.hyps.iter().find(|h| h.formula == "C7H12Cl2").unwrap();
    assert_eq!(
        (h.label.as_str(), h.level),
        ("loss_of_hydrogen_chloride", 4)
    );
}

#[test]
fn the_other_sets_do_not_have_these_reactions() {
    for profile in [None, Some("metabolism_I_II")] {
        let rules = Rules::parse_profile(FILE, profile).unwrap();
        for id in [
            "nitration",
            "nitrite_ester",
            "nitrate_ester",
            "nitrosation_at_carbon",
            "dehydrochlorination",
            "loss_of_hydrogen_chloride",
        ] {
            assert!(rules.rules.iter().all(|r| r.id != id), "{profile:?} {id}");
        }
    }
}

#[test]
fn the_products_of_a_link_are_read_with_the_set_they_were_made_with() {
    let of = |meta: &str| {
        let v = mzlab_core::json::parse(meta.as_bytes()).unwrap();
        Rules::parse_for(FILE, &v).unwrap().profile
    };
    assert_eq!(of(r#"{"parent":{"profile":"nitrate_photolysis"}}"#), NEW);
    // files written before the profile was kept, and a set only the user's own rule file has
    assert_eq!(of(r#"{"parent":{"mz":200.1}}"#), "photocatalysis");
    assert_eq!(of(r#"{"parent":{"profile":"mine"}}"#), "photocatalysis");
}

/// Denitration asks for a nitro group; a nitrate or nitrite ester of the same formula does not give it (#9548).
#[test]
fn esters_are_not_denitrated_like_nitro_compounds() {
    let denitrated = |formula: &str, smiles: &str| {
        let r = run(None, formula, smiles, 1);
        r.hyps.iter().any(|h| {
            h.label.contains("denitration")
                || h.alternatives.iter().any(|a| a.contains("denitration"))
        })
    };
    assert!(denitrated("C6H5NO2", "c1ccccc1[N+](=O)[O-]"));
    assert!(!denitrated("C6H5NO3", "c1ccccc1O[N+](=O)[O-]"));
    assert!(!denitrated("C6H5NO2", "c1ccccc1ON=O"));
}
