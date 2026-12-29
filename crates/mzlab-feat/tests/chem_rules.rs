//! The structure side of the rules of `fragrules/1`: each group and site on a small synthetic molecule, the products of the rules that compute one,
//! and the counterexamples where a rule must stay silent. Synthetic structures only.

use mzlab_core::msngraph::{tabella_regole, Expectation};
use mzlab_feat::chem::graph::Mol;
use mzlab_feat::chem::rules::{attese, unknown_names};

fn all_of(smiles: &str) -> Vec<Expectation> {
    attese(smiles, tabella_regole()).expect("valid SMILES")
}

fn ids(smiles: &str) -> Vec<String> {
    let mut v: Vec<String> = all_of(smiles).into_iter().map(|a| a.rule).collect();
    v.dedup();
    v
}

fn products(smiles: &str, rule: &str) -> Vec<String> {
    let mut v: Vec<String> = all_of(smiles)
        .into_iter()
        .filter(|a| a.rule == rule)
        .map(|a| a.formula)
        .collect();
    v.sort();
    v
}

#[test]
fn every_group_and_site_of_the_table_is_known() {
    assert_eq!(unknown_names(tabella_regole()), Vec::<String>::new());
}

#[test]
fn the_new_groups_are_found() {
    let g = |s: &str| Mol::parse(s).unwrap().groups_ext();
    assert!(g("CP(=O)(O)O").contains(&"phosphate"));
    assert!(g("COS(=O)(=O)O").contains(&"sulfate"));
    assert!(!g("CS(=O)(=O)N").contains(&"sulfate"));
    let glc = g("OCC1OC(Oc2ccccc2)C(O)C(O)C1O");
    assert!(glc.contains(&"o_glycoside") && !glc.contains(&"glucuronide"));
    let glcur = g("OC(=O)C1OC(Oc2ccccc2)C(O)C(O)C1O");
    assert!(glcur.contains(&"o_glycoside") && glcur.contains(&"glucuronide"));
    assert!(!g("OCC1OC(O)C(O)C(O)C1O").contains(&"o_glycoside"));
}

#[test]
fn groups_ext_keeps_the_groups_of_the_proof_rules() {
    for s in [
        "NCCCC(=O)O",
        "CCOC(=O)c1ccc(cc1)CNC(C)C",
        "Clc1ccc(cc1)[N+](=O)[O-]",
    ] {
        let m = Mol::parse(s).unwrap();
        let base = m.groups();
        let ext = m.groups_ext();
        assert!(base.iter().all(|g| ext.contains(g)));
        assert_eq!(ext.len(), base.len());
    }
}

#[test]
fn each_site_selects_its_rule() {
    let cases = [
        ("CCC(N)=O", "loss_nh3_amide"),
        ("NC(=O)NC", "loss_hnco_ureido"),
        ("CN(C)CCc1ccccc1", "loss_c2h7n_n_dimethyl"),
        ("CCNCc1ccccc1", "loss_c2h4_n_ethyl"),
        ("COC(=O)CC", "loss_ch4o_ester"),
        ("COCCN(C)C", "loss_ch4o_methoxy_ether"),
        ("CC(=O)OCC", "loss_c2h4o2_acetate"),
        ("CC(=O)Nc1ccccc1", "loss_c2h2o_acetyl"),
        ("CCS(=O)(=O)O", "loss_so3_sulfate_neg"),
        ("COc1ccccc1", "loss_ch3_radical_methoxyaryl"),
        ("CNC(=O)Oc1ccccc1", "loss_c2h3no_n_methylcarbamate"),
        ("O=c1cc(-c2ccccc2)oc2cc(O)ccc12", "loss_co2_ring_neg"),
        ("O=c1cc(-c2ccccc2)oc2cc(O)ccc12", "loss_c3o2_ring_neg"),
        ("CC1=CCCCC1", "rda_six_ring"),
        ("CCOC(=O)CC", "loss_alkene_ester"),
        ("C(NC)c1ccccc1", "ion_tropylium"),
        ("CCCN", "ion_immonium_alpha"),
        ("CC(=O)c1ccccc1", "ion_acylium"),
    ];
    for (s, id) in cases {
        assert!(ids(s).iter().any(|x| x == id), "{id} on {s}");
    }
}

#[test]
fn the_sites_are_not_found_where_the_structure_lacks_them() {
    assert!(!ids("CCC(=O)NC").contains(&"loss_nh3_amide".to_string()));
    assert!(!ids("CCOCC").contains(&"loss_ch4o_methoxy_ether".to_string()));
    assert!(!ids("CCC(=O)OC").contains(&"loss_c2h4o2_acetate".to_string()));
    assert!(!ids("Cc1ccccc1").contains(&"ion_tropylium".to_string()));
    assert!(!ids("CC1=CC=CC=C1").contains(&"rda_six_ring".to_string()));
}

#[test]
fn the_rules_compute_their_products_from_the_structure() {
    assert_eq!(products("CCOC(=O)CC", "loss_alkene_ester"), ["C2H4"]);
    assert_eq!(products("CC(C)OC(=O)CC", "loss_alkene_ester"), ["C3H6"]);
    assert_eq!(products("CC1=CCCCC1", "rda_six_ring"), ["C2H4", "C5H8"]);
    assert_eq!(products("C(NC)c1ccccc1", "ion_tropylium"), ["C7H7"]);
    assert_eq!(products("CCCN", "ion_immonium_alpha"), ["CH4N"]);
    assert_eq!(
        products("CC(=O)c1ccccc1", "ion_acylium"),
        ["C2H3O", "C7H5O"]
    );
    let t = all_of("CCOC(=O)CC");
    assert!(t.iter().any(|a| a.rule == "ion_acylium" && a.ione));
    assert!(t.iter().all(|a| a.rule != "loss_alkene_ester" || !a.ione));
}

#[test]
fn counterexamples_give_no_loss() {
    // an aromatic OH is not an alcohol and an aromatic NH2 is not the primary amine of the rule
    assert!(!ids("Oc1ccccc1").contains(&"loss_h2o_alcohol".to_string()));
    assert!(!ids("Nc1ccccc1").contains(&"loss_nh3_amine".to_string()));
    assert!(ids("NCCCC(=O)O").contains(&"loss_nh3_amine".to_string()));
    // a glucuronide does not lose a hexose
    assert!(!ids("OC(=O)C1OC(Oc2ccccc2)C(O)C(O)C1O").contains(&"loss_hexose".to_string()));
    assert!(ids("OCC1OC(Oc2ccccc2)C(O)C(O)C1O").contains(&"loss_hexose".to_string()));
}

#[test]
fn a_rule_that_reads_the_structure_without_a_product_gives_nothing() {
    assert!(!ids("CCOC(=O)CC").contains(&"remote_fixed_charge".to_string()));
}

/// How many of the observed neutral losses the rules expect of the structure.
fn explained(smiles: &str, losses: &[&str]) -> usize {
    let t = all_of(smiles);
    let hill =
        |f: &str| mzlab_core::elements::fmt(&mzlab_core::elements::parse_formula(f).unwrap());
    losses
        .iter()
        .filter(|p| t.iter().any(|a| !a.ione && a.formula == hill(p)))
        .count()
}

#[test]
fn the_true_structure_expects_more_of_the_observed_losses_than_its_decoy() {
    // A: an amino acid, [M+H]+ loses NH3, H2O and HCOOH; the decoy has the same formula and no acid
    let a = ["NH3", "H2O", "CH2O2"];
    assert_eq!(explained("NCCCC(=O)O", &a), 3);
    assert!(explained("OCC(N)CC=O", &a) < 3);
    // B: an ethyl ester of an N-isopropylbenzylamine loses propene and ethene
    let b = ["C3H6", "C2H4"];
    assert_eq!(explained("CCOC(=O)c1ccc(cc1)CNC(C)C", &b), 2);
    assert!(explained("COCc1ccc(cc1)CNCC", &b) < 2);
    // C: a nitro-chloro-arene loses NO2, NO and HCl
    let c = ["NO2", "NO", "HCl"];
    assert_eq!(explained("Clc1ccc(cc1)[N+](=O)[O-]", &c), 3);
    assert!(explained("Clc1ccc(cc1)CCO", &c) < 3);
}

#[test]
fn direct_ammonia_loss_checks_isomers_without_hiding_alternatives() {
    use mzlab_core::msngraph::{Activation, DirectFragment};
    use mzlab_feat::chem::rules::{check_loss, LossSupport::*};
    let check = |smiles: Option<&str>, adduct: &str| {
        let m = smiles.map(|s| Mol::parse(s).unwrap());
        let ion = DirectFragment {
            precursor: "C3H8NO",
            product: "C3H5O",
            adduct,
            product_charge: 1,
            activation: Activation::Beam,
        };
        check_loss(tabella_regole(), &ion, m.as_ref())
            .into_iter()
            .map(|(r, support)| (r.id.as_str(), support))
            .collect::<Vec<_>>()
    };
    let pair = |amide, amine| vec![("loss_nh3_amide", amide), ("loss_nh3_amine", amine)];
    assert_eq!(
        check(Some("CCC(N)=O"), "[M+H]+"),
        pair(Compatible, Incompatible)
    );
    assert_eq!(
        check(Some("NCCC=O"), "[M+H]+"),
        pair(Incompatible, Compatible)
    );
    assert_eq!(
        check(Some("CC(=O)NC"), "[M+H]+"),
        pair(Incompatible, Incompatible)
    );
    for s in [None, Some("CC(N)=O"), Some("CCC(=O)[NH3+]")] {
        assert_eq!(check(s, "[M+H]+"), pair(Unchecked, Unchecked));
    }
    assert_eq!(
        check(Some("C=CC=O"), "[M+NH4]+"),
        [("loss_nh3_ammonium_adduct", NoPredicate)]
    );
}

#[test]
fn linked_co_checks_only_the_supported_first_step_against_the_original_structure() {
    use mzlab_core::msngraph::{Activation, DirectFragment};
    use mzlab_feat::chem::rules::{check_linked_loss, LossSupport::*};
    let first = DirectFragment {
        precursor: "C3H8NO",
        product: "C3H5O",
        adduct: "[M+H]+",
        product_charge: 1,
        activation: Activation::Beam,
    };
    let mut next = DirectFragment {
        precursor: "C3H5O",
        product: "C2H5",
        activation: Activation::CidTrap,
        ..first
    };
    for (smiles, expected) in [
        (Some("CCC(N)=O"), Compatible),
        (Some("NCCC=O"), Incompatible),
        (Some("C=CC=O"), Unchecked),
        (None, Unchecked),
    ] {
        let candidate = smiles.map(|s| Mol::parse(s).unwrap());
        let rows = check_linked_loss(tabella_regole(), &first, &next, candidate.as_ref());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].dependent.id, "loss_co_acylium");
        assert_eq!(rows[0].first_steps.len(), 1);
        assert_eq!(rows[0].first_steps[0].0.id, "loss_nh3_amide");
        assert_eq!(rows[0].first_steps[0].1, expected);
    }
    next.precursor = "C4H5O";
    assert!(check_linked_loss(tabella_regole(), &first, &next, None).is_empty());
}

#[test]
fn gas_loss_report_keeps_one_ion_with_alternatives_and_linked_sources() {
    use mzlab_core::json::parse;
    use mzlab_core::msngraph::{Activation, DirectFragment};
    use mzlab_feat::chem::loss_report::{report, Observation::*};
    let first = Resolved(DirectFragment {
        precursor: "C3H8NO",
        product: "C3H5O",
        adduct: "[M+H]+",
        product_charge: 1,
        activation: Activation::Beam,
    });
    let next = Resolved(DirectFragment {
        precursor: "C3H5O",
        product: "C2H5",
        adduct: "[M+H]+",
        product_charge: 1,
        activation: Activation::CidTrap,
    });
    let m = Mol::parse("NCCC=O").unwrap();
    let text = report(&first, Some(&next), Some(&m));
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(doc.get("schema").unwrap().str(), Some("gas-loss/1"));
    let rows = doc.get("direct").unwrap().arr();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get("support").unwrap().str(), Some("incompatible"));
    assert_eq!(rows[1].get("support").unwrap().str(), Some("compatible"));
    for row in rows {
        let r = row.get("rule").unwrap();
        assert!(!r.get("refs").unwrap().arr().is_empty());
        // The engine serializes NH3 in Hill order for a carbon-free formula.
        assert_eq!(r.get("loss").unwrap().str(), Some("H3N"));
    }
    assert_eq!(
        rows[0].get("rule").unwrap().get("refs").unwrap().arr()[0]
            .get("doi")
            .unwrap()
            .str(),
        Some("10.1016/j.chroma.2010.02.049")
    );
    let paths = doc.get("sequential").unwrap().arr();
    assert_eq!(paths.len(), 1);
    let ids = paths[0].get("after").unwrap().arr();
    assert_eq!(ids.len(), 1);
    assert_eq!(ids[0].str(), Some("loss_nh3_amide"));
    for (a, b, n) in [
        (&Nominal, Some(&next), 0),
        (&first, Some(&Nominal), 2),
        (&first, None, 2),
        (&first, Some(&first), 2),
    ] {
        let d = parse(report(a, b, None).as_bytes()).unwrap();
        assert_eq!(d.get("direct").unwrap().arr().len(), n);
        assert!(d.get("sequential").unwrap().arr().is_empty());
    }
}

fn gas_path_fixture(
    a: &str,
    b: &str,
    c: &str,
) -> (mzlab_core::msngraph::Graph, mzlab_core::msntree_build::Tree) {
    use mzlab_core::elements::{mass, parse_formula, ELECTRON};
    use mzlab_core::msngraph::{build, Input, Options, Spettro};
    use mzlab_core::msntree_build::{tree_of, Grouping};
    let ion = |f: &str| mass(&parse_formula(f).unwrap()) - ELECTRON;
    let path = [
        (ion(a), "HCD".to_owned(), 25.0),
        (ion(b), "CID".to_owned(), 30.0),
    ];
    let tree = tree_of(
        [(1, None), (2, Some(&path[..1])), (3, Some(&path[..]))],
        &Grouping::default(),
    );
    let peak = |f| Spettro {
        mz: vec![ion(f)],
        rel: vec![100.0],
    };
    let graph = build(
        &Input {
            tree: &tree,
            ms1: Some(&peak(a)),
            spettri: &[peak(b), peak(c)],
            widths: &[],
            polarita: 1,
        },
        &Options {
            formula: Some("C3H7NO+H".into()),
            ..Options::default()
        },
    );
    (graph, tree)
}

fn has_linked_evidence(text: &str) -> bool {
    use mzlab_core::json::parse;
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(doc.get("direct").unwrap().arr().len(), 2);
    let linked = doc.get("linked").is_some();
    assert_eq!(
        doc.get("sequential").unwrap().arr().len(),
        usize::from(linked)
    );
    linked
}

#[test]
fn loss_report_requires_measured_edges_and_matching_scan_ancestry() {
    use mzlab_core::msngraph::{Activation, DirectFragment, Graph};
    use mzlab_core::msntree_build::Tree;
    use mzlab_feat::chem::loss_report::{observed_report, Acquired};
    let (a, b, c) = ("C3H8NO", "C3H5O", "C2H5");
    let (graph, tree) = gas_path_fixture(a, b, c);
    let edge = |level| {
        graph
            .edges
            .iter()
            .position(|e| e.misure.iter().any(|m| m.level == level))
            .unwrap()
    };
    let first = || Acquired {
        edge: edge(2),
        spectrum: 0,
        ion: DirectFragment {
            precursor: a,
            product: b,
            adduct: "[M+H]+",
            product_charge: 1,
            activation: Activation::Beam,
        },
    };
    let next = || Acquired {
        edge: edge(3),
        spectrum: 1,
        ion: DirectFragment {
            precursor: b,
            product: c,
            activation: Activation::CidTrap,
            ..first().ion
        },
    };
    let check = |g: &Graph, t: &Tree, second| {
        let text = observed_report(g, t, first(), Some(second), None).unwrap();
        has_linked_evidence(&text)
    };
    assert!(check(&graph, &tree, next()));
    // A matching count cannot turn one scan into two observations.
    for (index, level) in [(0, 2), (1, 3)] {
        let mut pooled = tree.clone();
        let mut repeated = graph.clone();
        let scans = &mut pooled.nodes[index].scans;
        scans.push(scans[0]);
        repeated.edges[edge(level)].misure[0].n_scans = scans.len();
        if level == 2 {
            assert!(observed_report(&repeated, &pooled, first(), None, None).is_none());
        } else {
            assert!(!check(&repeated, &pooled, next()));
        }
        pooled.nodes[index].scans[1] = 3;
        assert!(check(&repeated, &pooled, next()));
    }
    let mut reused = tree.clone();
    reused.nodes[1].scans = tree.nodes[0].scans.clone();
    assert!(!check(&graph, &reused, next()));
    let mut other = tree.clone();
    other.nodes[1].key[0].2 += 1.0;
    assert!(!check(&graph, &other, next()));
    other = tree.clone();
    other.nodes[1].parent = None;
    assert!(!check(&graph, &other, next()));
    assert!(!check(&graph, &tree, first()));
    let mut absent = graph.clone();
    absent.edges[edge(3)].misure[0].rel = 0.0;
    assert!(!check(&absent, &tree, next()));
    let mut wrong = first();
    wrong.ion.adduct = "[M+Na]+";
    assert!(observed_report(&graph, &tree, wrong, None, None).is_none());
    let mut wrong = first();
    wrong.ion.product = c;
    assert!(observed_report(&graph, &tree, wrong, None, None).is_none());
    let mut wrong = first();
    wrong.ion.product_charge = -1;
    assert!(observed_report(&graph, &tree, wrong, None, None).is_none());
    let mut wrong = first();
    wrong.ion.activation = Activation::CidTrap;
    assert!(observed_report(&graph, &tree, wrong, None, None).is_none());
}

#[test]
fn gas_path_checks_the_source_and_each_contributing_scan() {
    use mzlab_core::json::parse;
    use mzlab_core::msngraph::{Activation, DirectFragment, ScanFacts as Scan};
    use mzlab_feat::chem::loss_report::{source_report, Acquired, Source};
    let (a, b, c) = ("C3H8NO", "C3H5O", "C2H5");
    let (graph, tree) = gas_path_fixture(a, b, c);
    let sha = "a".repeat(64);
    let scan = |level| Scan {
        level,
        polarity: 1,
        charge: None,
    };
    let mut scans = [scan(1), scan(2), scan(3)];
    let run = |rows: &[Scan], actual: &str, assigned: &str| {
        let source = Source {
            graph: &graph,
            tree: &tree,
            scans: rows,
            sha256_idx: actual,
        };
        let ion = |level, precursor, product, activation| Acquired {
            edge: graph
                .edges
                .iter()
                .position(|e| e.misure.iter().any(|m| m.level == level))
                .unwrap(),
            spectrum: usize::from(level - 2),
            ion: DirectFragment {
                precursor,
                product,
                adduct: "[M+H]+",
                product_charge: 1,
                activation,
            },
        };
        source_report(
            &source,
            assigned,
            ion(2, a, b, Activation::Beam),
            Some(ion(3, b, c, Activation::CidTrap)),
            None,
        )
    };
    let linked = |rows: &[Scan]| {
        let text = run(rows, &sha, &sha).unwrap();
        let doc = parse(text.as_bytes()).unwrap();
        assert_eq!(doc.get("direct").unwrap().arr().len(), 2);
        doc.get("linked").is_some()
    };
    assert!(linked(&scans));
    assert!(run(&scans, &sha, &"b".repeat(64)).is_none());
    assert!(run(&scans, "", "").is_none());
    assert!(run(&scans[..1], &sha, &sha).is_none());
    assert!(!linked(&scans[..2]));
    scans[2].polarity = -1;
    assert!(!linked(&scans));
    scans[2] = scan(2);
    assert!(!linked(&scans));
    scans[1].charge = Some(2);
    assert!(run(&scans, &sha, &sha).is_none());
    scans[1] = scan(2);
    scans[1].polarity = 0;
    assert!(run(&scans, &sha, &sha).is_none());
}

#[test]
fn loss_groups_report_only_independent_formulas_with_a_named_adduct() {
    use mzlab_core::json::parse;
    use mzlab_core::msngraph::{Kept, Options, ScanFacts as Scan};
    use mzlab_feat::chem::loss_report::groups_text;
    let (a, b, c) = ("C3H8NO", "C3H5O", "C2H5");
    let (mut graph, tree) = gas_path_fixture(a, b, c);
    let scan = |level| Scan {
        level,
        polarity: 1,
        charge: None,
    };
    graph.kept = Some(Box::new(Kept {
        tree,
        scans: vec![scan(1), scan(2), scan(3)],
        sha256_idx: "a".repeat(64),
    }));
    let named = Options {
        formula: Some("C3H7NO+H".into()),
        ..Options::default()
    };
    let items = |text: &str| {
        let doc = parse(text.as_bytes()).unwrap();
        let set = doc.get("loss_groups").unwrap().clone();
        let n = set.get("items").unwrap().arr().len();
        (set.get("skipped").and_then(|s| s.str().map(String::from)), n)
    };
    let text = groups_text("{\"schema\":\"msn-graph/1\"}", &graph, &named).unwrap();
    // the arc of the MS2 scan, and the same arc followed into the MS3 scan
    assert_eq!(items(&text), (None, 2));
    assert!(text.contains(r#""via":{"to":"n2""#));
    // the report of one arc is the one the engine writes for its ions
    let doc = parse(text.as_bytes()).unwrap();
    let first = &doc.get("loss_groups").unwrap().get("items").unwrap().arr()[0];
    assert_eq!(
        first.get("report").unwrap().get("schema").unwrap().str(),
        Some("gas-loss/1")
    );
    // a charge alone names no adduct, and no source means nothing to check
    let unnamed = Options {
        formula: Some("C3H8NO+".into()),
        ..Options::default()
    };
    let text = groups_text("{\"schema\":\"msn-graph/1\"}", &graph, &unnamed).unwrap();
    assert_eq!(items(&text), (Some("no_adduct".into()), 0));
    graph.kept = None;
    let text = groups_text("{\"schema\":\"msn-graph/1\"}", &graph, &named).unwrap();
    assert_eq!(items(&text), (Some("no_source".into()), 0));
}
