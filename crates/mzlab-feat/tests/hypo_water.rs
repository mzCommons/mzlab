//! Water treatment profiles. All parent and product fixtures are synthetic.
use mzlab_feat::chem::graph::Mol;
use mzlab_feat::hypo::*;

const FILE: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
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

#[test]
fn phenol_substitution_preserves_the_halogen_counts_in_both_polarities() {
    for polarity in [1, -1] {
        let r = run(Some("chlorination"), "C8H10O", "CCc1ccc(O)cc1", polarity);
        for formula in ["C8H9ClO", "C8H9BrO", "C8H8Cl2O", "C8H8Br2O", "C8H8BrClO"] {
            assert!(r.hyps.iter().any(|h| h.formula == formula), "{formula}");
        }
        for structure in ["", "OCC=CC=CCC"] {
            let other = run(Some("chlorination"), "C8H10O", structure, polarity);
            assert!(!other
                .hyps
                .iter()
                .any(|h| h.formula.contains("Cl") || h.formula.contains("Br")));
        }
    }
}

#[test]
fn ozone_requires_a_tertiary_amine_and_only_adds_one_oxygen() {
    for structure in ["", "CCCCN", "CCNCC", "CCN(C)C"] {
        let r = run(Some("ozonation"), "C4H11N", structure, 1);
        assert_eq!(
            r.hyps.iter().any(|h| h.formula == "C4H11NO"),
            structure == "CCN(C)C"
        );
        assert!(!r.hyps.iter().any(|h| h.formula == "C4H11NO2"));
    }
}

/// An aromatic ring without a hydroxyl takes chlorine, not bromine; two at the default chain of two steps, three when the chain is raised (#9287; rule chosen on half of the CHLORINETPS parents).
#[test]
fn an_aromatic_ring_takes_chlorine_without_a_phenol() {
    for polarity in [1, -1] {
        let r = run(Some("chlorination"), "C8H11N", "NCCc1ccccc1", polarity);
        for formula in ["C8H10ClN", "C8H9Cl2N"] {
            assert!(r.hyps.iter().any(|h| h.formula == formula), "{formula}");
        }
        assert!(!r.hyps.iter().any(|h| h.formula.contains("Br")));
        assert!(!r.hyps.iter().any(|h| h.formula == "C8H8Cl3N"));
    }
}
