//! The key `loss_groups` of an `msn-graph/1` (`chem::loss_report::groups_text`) on a synthetic MS2 and MS3 path.

mod common;
use common::gas_path_fixture;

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
        (
            set.get("skipped").and_then(|s| s.str().map(String::from)),
            n,
        )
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

/// One MS2 scan of C3H7O3+ with two fragments: the loss of water (never a basis for a group alone) and the loss of formic acid (needs a carboxylic acid).
fn two_arcs() -> (mzlab_core::msngraph::Graph, mzlab_core::msntree_build::Tree) {
    use mzlab_core::elements::{mass, parse_formula, ELECTRON};
    use mzlab_core::msngraph::{build, Input, Options, Spettro};
    use mzlab_core::msntree_build::{tree_of, Grouping};
    let ion = |f: &str| mass(&parse_formula(f).unwrap()) - ELECTRON;
    let path = [(ion("C3H7O3"), "HCD".to_owned(), 25.0)];
    let tree = tree_of([(1, None), (2, Some(&path[..1]))], &Grouping::default());
    let ms1 = Spettro {
        mz: vec![ion("C3H7O3")],
        rel: vec![100.0],
    };
    let ms2 = Spettro {
        mz: vec![ion("C2H5O"), ion("C3H5O2")],
        rel: vec![60.0, 100.0],
    };
    let graph = build(
        &Input {
            tree: &tree,
            ms1: Some(&ms1),
            spettri: &[ms2],
            widths: &[],
            polarita: 1,
        },
        &Options {
            formula: Some("C3H6O3+H".into()),
            ..Options::default()
        },
    );
    (graph, tree)
}

#[test]
fn loss_groups_support_counts_each_ion_once_and_never_by_water_alone() {
    use mzlab_core::json::parse;
    use mzlab_core::msngraph::{Kept, Options, ScanFacts as Scan};
    use mzlab_feat::chem::loss_report::groups_text;
    let (mut graph, tree) = two_arcs();
    let scan = |level| Scan {
        level,
        polarity: 1,
        charge: None,
    };
    graph.kept = Some(Box::new(Kept {
        tree,
        scans: vec![scan(1), scan(2)],
        sha256_idx: "a".repeat(64),
    }));
    let o = Options {
        formula: Some("C3H6O3+H".into()),
        smiles: Some("CC(O)C(=O)O".into()),
        ..Options::default()
    };
    let text = groups_text("{\"schema\":\"msn-graph/1\"}", &graph, &o).unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let items = doc
        .get("loss_groups")
        .unwrap()
        .get("items")
        .unwrap()
        .arr()
        .to_vec();
    assert_eq!(items.len(), 2, "{text}");
    let group = |item: &mzlab_core::json::Value, name: &str| {
        item.get("support")
            .unwrap()
            .arr()
            .iter()
            .find(|g| g.get("group").unwrap().str() == Some(name))
            .cloned()
            .unwrap_or_else(|| panic!("no group {name} in {text}"))
    };
    let water = items
        .iter()
        .find(|i| {
            i.get("report")
                .unwrap()
                .get("direct")
                .unwrap()
                .arr()
                .iter()
                .all(|d| d.get("rule").unwrap().get("loss").unwrap().str() == Some("H2O"))
        })
        .unwrap();
    let acid = group(water, "carboxylic_acid");
    // the water rule alone is weak, and the ion of formic acid is the one independent ion that names the group
    assert_eq!(acid.get("weak_only").unwrap().bool(), Some(true));
    assert_eq!(acid.get("in_structure").unwrap().bool(), Some(true));
    assert_eq!(acid.get("ions").unwrap().arr().len(), 1);
    // an alcohol has water as its only rule here: no ion supports it
    let alcohol = group(water, "alcohol");
    assert!(alcohol.get("ions").unwrap().arr().is_empty());
    // the formic acid loss is supported by nothing, since water never counts as support
    let formic = items.iter().find(|i| !std::ptr::eq(*i, water)).unwrap();
    assert!(group(formic, "carboxylic_acid")
        .get("ions")
        .unwrap()
        .arr()
        .is_empty());
    // no structure: the group is not tested, and the ions still count
    let o = Options { smiles: None, ..o };
    let text = groups_text("{\"schema\":\"msn-graph/1\"}", &graph, &o).unwrap();
    assert!(text.contains(r#""in_structure":null"#));
}
