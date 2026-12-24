//! `propose_with`: each proposal that is also a parameter of an `estimate/1` quotes its evidence; nothing else changes, and no estimate gives the same bytes.

use mzlab_core::json::{parse, Value};
use mzlab_llm::params_rules::{propose_text, propose_text_with};

const INSPECTION: &str = include_str!("data/inspection_g01.json");
const ESTIMATE: &str = include_str!("data/estimate_g01.json");

fn registry() -> Vec<mzlab_core::step::Step> {
    let steps = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/schemi/steps-1.json"
    ))
    .unwrap();
    mzlab_core::step::registry_from_value(&parse(&steps).unwrap()).unwrap()
}

fn doc(text: &str) -> Value {
    parse(text.as_bytes()).unwrap()
}

#[test]
fn no_estimate_is_the_plain_proposal() {
    let plain = propose_text(INSPECTION.trim_end(), "", &registry()).unwrap();
    assert_eq!(
        propose_text_with(INSPECTION.trim_end(), "", "", &registry()).unwrap(),
        plain
    );
    assert!(!plain.contains("\"estimate\""));
}

#[test]
fn a_shared_parameter_quotes_the_estimate_and_keeps_its_own_value() {
    let plain = doc(&propose_text(INSPECTION.trim_end(), "", &registry()).unwrap());
    let with = doc(&propose_text_with(INSPECTION.trim_end(), "", ESTIMATE, &registry()).unwrap());
    let (a, b) = (
        plain.get("proposals").unwrap().arr(),
        with.get("proposals").unwrap().arr(),
    );
    assert_eq!(a.len(), b.len());
    let mut quoted = Vec::new();
    for (p, q) in a.iter().zip(b) {
        let name = format!(
            "{}.{}",
            q.get("step").unwrap().str().unwrap(),
            q.get("name").unwrap().str().unwrap()
        );
        // the rule's own number, rule, signals and confidence are untouched
        for k in [
            "value",
            "rule",
            "signals",
            "confidence",
            "range_ok",
            "proof",
        ] {
            assert_eq!(
                format!("{:?}", p.get(k)),
                format!("{:?}", q.get(k)),
                "{name} {k}"
            );
        }
        if let Some(e) = q.get("estimate") {
            assert!(
                e.get("from").is_some() && e.get("rule").is_some() && e.get("files").is_some(),
                "{name}"
            );
            quoted.push(name);
        }
    }
    // floor and min_height of detect, the min_height of the table filter has no estimate parameter; the aligned tol_da is not a rule target
    assert_eq!(
        quoted,
        ["features.detect@3.floor", "features.detect@3.min_height"],
        "{quoted:?}"
    );
}
