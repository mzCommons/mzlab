//! `flow batch` with the TP option: the molecule goes in `flowbatch/1`, each group has its `parent.json` as an input, a molecule that cannot be used ends with
//! exit 5 and the groups without TP, and nothing changes without `--tp`.

use mzlab_core::flow::auto::Facts;
use mzlab_core::json::{self, Value};

use super::{args, dir, facts, group, run_with, series};

fn dry(extra: &[&str], resolution: &str) -> (u8, Value) {
    let root = dir("tp");
    let all: Vec<(std::path::PathBuf, Facts)> = series()
        .into_iter()
        .map(|(n, b)| {
            let f = Facts {
                resolution: resolution.into(),
                ..facts(n, &b)
            };
            (root.join("data").join(n), f)
        })
        .collect();
    let mut flags = vec!["--dry-run", "--json"];
    flags.extend(extra);
    let o = run_with(args(&root.join("out"), &flags), all, Vec::new());
    let _ = std::fs::remove_dir_all(&root);
    (o.code, json::parse(&o.stdout).unwrap())
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::str)
}

#[test]
fn a_formula_puts_the_molecule_and_the_chain_of_each_group_in_the_document() {
    let (code, doc) = dry(&["--tp", "C10H12N2O2", "--tp-max", "30"], "hr");
    assert_eq!(code, 0);
    assert_eq!(text(doc.get("tp").unwrap(), "state"), Some("formula"));
    let t = group(&doc).get("tp").unwrap();
    assert_eq!(text(t, "status"), Some("planned"));
    assert!(t.get("steps").unwrap().arr().len() >= 3);
}

#[test]
fn a_unit_resolution_group_gets_the_weak_search_only() {
    let (code, doc) = dry(&["--tp", "C10H12N2O2"], "lr");
    assert_eq!(code, 0);
    assert_eq!(text(group(&doc).get("tp").unwrap(), "status"), Some("weak"));
}

#[test]
fn a_molecule_that_cannot_be_used_ends_with_exit_5_and_plans_without_tp() {
    let (code, doc) = dry(&["--tp", "nosuchmolecule"], "hr");
    assert_eq!(code, 5);
    assert_eq!(text(doc.get("tp").unwrap(), "state"), Some("unknown"));
    assert!(group(&doc)
        .get("tp")
        .is_none_or(|t| text(t, "status") != Some("planned")));
}

#[test]
fn without_tp_the_document_has_no_tp_key() {
    let (code, doc) = dry(&[], "hr");
    assert_eq!(code, 0);
    assert!(doc.get("tp").is_none());
    assert!(group(&doc).get("tp").is_none());
}

#[test]
fn every_group_of_a_run_has_the_parent_next_to_its_samples() {
    let root = dir("tp_run");
    let all: Vec<_> = series()
        .into_iter()
        .map(|(n, b)| (root.join("data").join(n), facts(n, &b)))
        .collect();
    for (p, _) in &all {
        let name = p.file_name().unwrap().to_str().unwrap();
        let bytes = series().into_iter().find(|(n, _)| *n == name).unwrap().1;
        std::fs::write(p, bytes).unwrap();
    }
    let a = args(&root.join("out"), &["--tp", "C10H12N2O2"]);
    let _ = run_with(a, all, Vec::new());
    let parent = std::fs::read_to_string(root.join("out/g1/parent.json")).unwrap();
    assert!(parent.contains("\"formula\":\"C10H12N2O2\""));
    let _ = std::fs::remove_dir_all(&root);
}
