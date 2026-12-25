//! The reaction network of `tp.generate` (`HypoParams::rule_network`): a step may use the functional groups an earlier step of the same path made.
//! Invented rules and parents; the real rule file is read only for the checks that need it.

use std::path::Path;

use mzlab_feat::hypo::*;

const CHAIN: &str = r#"{"format":"regole_tp","version":3,"default_profile":"p","profiles":{"p":{"rules":[
 {"id":"to_aldehyde","formula_delta":"-H2","max_steps":1,"prediction_level":3,"source":"transformation_table","rt_direction":"free","requires":{"groups_any":["alcohol"]},"creates":["aldehyde"]},
 {"id":"to_acid","formula_delta":"+O","max_steps":1,"prediction_level":3,"source":"transformation_table","rt_direction":"more_polar","requires":{"groups":["aldehyde"]},"creates":["carboxylic_acid"]},
 {"id":"lose_co2","formula_delta":"-CO2","max_steps":1,"prediction_level":3,"source":"transformation_table","rt_direction":"free","requires":{"groups":["carboxylic_acid"]}}
]}}}"#;

fn groups(g: &[&str]) -> Vec<String> {
    g.iter().map(|s| s.to_string()).collect()
}

fn run(rules: &Rules, formula: &str, g: Option<&[String]>, steps: u8, network: bool) -> Registry {
    let inp = Inputs {
        parent: formula,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: g,
    };
    let p = HypoParams {
        max_steps: steps,
        rule_network: network,
        ..HypoParams::default()
    };
    generate(rules, &inp, &p).unwrap()
}

fn find<'a>(r: &'a Registry, label: &str) -> Option<&'a Hypothesis> {
    r.hyps.iter().find(|h| h.label == label)
}

/// A product whose second rule needs a group the first made is among the candidates with the network, and not with the flat table.
#[test]
fn a_rule_that_needs_a_group_made_by_the_step_before_fires_only_in_the_network() {
    let rules = Rules::parse(CHAIN.as_bytes()).unwrap();
    let g = groups(&["alcohol"]);
    let flat = run(&rules, "C6H14O", Some(&g), 3, false);
    assert_eq!(flat.hyps.len(), 1);
    assert!(find(&flat, "to_aldehyde").is_some());
    let net = run(&rules, "C6H14O", Some(&g), 3, true);
    assert_eq!(
        net.hyps.len(),
        3,
        "{:?}",
        net.hyps.iter().map(|h| &h.label).collect::<Vec<_>>()
    );
    let acid = find(&net, "to_aldehyde+to_acid").unwrap();
    assert_eq!((acid.formula.as_str(), acid.steps), ("C6H12O2", 2));
    let gone = find(&net, "to_aldehyde+to_acid+lose_co2").unwrap();
    assert_eq!((gone.formula.as_str(), gone.steps), ("C5H12", 3));
    // two steps are not enough for the third rule
    assert_eq!(run(&rules, "C6H14O", Some(&g), 2, true).hyps.len(), 2);
}

/// Without the structure there are no groups to carry: the network is the flat table.
#[test]
fn without_the_structure_or_the_creates_the_network_is_the_flat_table() {
    let rules = Rules::parse(CHAIN.as_bytes()).unwrap();
    assert_eq!(
        run(&rules, "C6H14O", None, 3, true).hyps,
        run(&rules, "C6H14O", None, 3, false).hyps
    );
    let bare = CHAIN
        .replace(r#","creates":["aldehyde"]"#, "")
        .replace(r#","creates":["carboxylic_acid"]"#, "");
    let rules = Rules::parse(bare.as_bytes()).unwrap();
    let g = groups(&["alcohol"]);
    let (a, b) = (
        run(&rules, "C6H14O", Some(&g), 3, true),
        run(&rules, "C6H14O", Some(&g), 3, false),
    );
    assert_eq!(a.hyps, b.hyps);
}

/// With the bundled rules the network only adds: every flat hypothesis is there with no more steps, and a sulfide that is oxidised to the sulfone can lose SO2.
#[test]
fn the_bundled_rules_in_a_network_keep_the_flat_hypotheses_and_add_the_steps_that_follow() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../TP_Mine/data/regole_tp_3.json");
    let rules = Rules::parse(&std::fs::read(path).unwrap()).unwrap();
    let g = groups(&["aromatic_ring", "sulfide"]);
    let flat = run(&rules, "C7H8S", Some(&g), 2, false);
    let net = run(&rules, "C7H8S", Some(&g), 2, true);
    for h in &flat.hyps {
        let n = net.hyps.iter().find(|x| x.formula == h.formula).unwrap();
        assert!(n.steps <= h.steps, "{}", h.formula);
    }
    assert!(find(&flat, "s_oxidation_sulfone+desulfonylation_so2").is_none());
    let h = find(&net, "s_oxidation_sulfone+desulfonylation_so2").expect("sulfone, then SO2");
    assert_eq!((h.formula.as_str(), h.steps), ("C7H8", 2));
    assert!(net.hyps.len() > flat.hyps.len());
    // the registry says it was a network, and the same run twice gives the same bytes
    let json = net.to_json();
    assert!(json.contains("\"rule_network\":true"));
    assert!(!flat.to_json().contains("rule_network"));
    assert_eq!(json, run(&rules, "C7H8S", Some(&g), 2, true).to_json());
}

/// A group a rule `creates` is one `Mol::groups()` can name: a typo would make the step silently useless.
#[test]
fn every_group_the_bundled_rules_create_is_a_known_group() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../TP_Mine/data/regole_tp_3.json");
    let rules = Rules::parse(&std::fs::read(path).unwrap()).unwrap();
    let made: Vec<&String> = rules.rules.iter().flat_map(|r| &r.creates).collect();
    assert!(made.len() > 20);
    for g in made {
        assert!(
            mzlab_feat::chem::rules::BASE_GROUPS.contains(&g.as_str()),
            "{g}"
        );
    }
}
