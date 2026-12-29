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
