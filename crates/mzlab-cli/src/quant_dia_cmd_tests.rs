//! `quant dia` on the invented runs of `tests/data/pepdia`.

use mzlab_core::json::{parse, Value};

fn at(name: &str) -> String {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/pepdia/");
    format!("{folder}{name}")
}

fn run(a: &[&str]) -> crate::Outcome {
    let head = ["quant", "dia"].iter().chain(a);
    crate::execute(&head.map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn two_runs_with_a_library_and_its_tables() {
    let (a, b, l) = (at("run_a.mzML"), at("run_b.mzML"), at("library.tsv"));
    let o = run(&[&a, &b, "--library", &l, "--threads", "1"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = parse(&o.stdout).unwrap();
    assert_eq!(
        doc.get("schema").and_then(Value::str),
        Some("peptide-dia/1")
    );
    let n = doc.get("precursors").map_or(0, |v| v.arr().len());
    assert!(n >= 216, "{n}");
    let csv = run(&[&a, &b, "--library", &l, "--format", "csv"]);
    let text = String::from_utf8(csv.stdout).unwrap();
    assert_eq!(text.lines().count(), n + 1);
    assert!(text
        .lines()
        .next()
        .unwrap()
        .ends_with("run_a.mzML,run_b.mzML"));
}

#[test]
fn what_cannot_be_done_has_its_code() {
    let (a, l, f) = (at("run_a.mzML"), at("library.tsv"), at("proteins.fasta"));
    let dda = at("../pepsearch/run.mzML");
    for (args, code) in [
        (vec![a.as_str()], 2),
        (vec!["--library", &l], 2),
        (vec![&a, "--library", &l, "--fasta", &f], 2),
        (vec![&a, "--library", &l, "--set", "odd=1"], 2),
        (vec![&a, "--library", &l, "--set", "missed=1"], 2),
        (vec![&a, "--library", &f], 4),
        (vec![&a, "--fasta", &l], 4),
        (vec![&dda, "--library", &l], 1),
        (vec!["missing.mzML", "--library", &l], 4),
        (vec![&a, "--library", "missing.tsv"], 4),
    ] {
        let o = run(&args);
        assert_eq!(o.code, code, "{args:?}: {}", o.stderr);
    }
}
