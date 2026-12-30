//! `quant peptides` on the invented runs of `tests/data/peptide_panel`: the labelled peptide is 50, the light one half, twice or as much as it.

use mzlab_core::json::{parse, Value};

fn at(name: &str) -> String {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/peptide_panel/"
    );
    format!("{folder}{name}")
}

fn run(a: &[&str]) -> crate::Outcome {
    let head = ["quant", "peptides"].iter().chain(a);
    crate::execute(&head.map(|s| s.to_string()).collect::<Vec<_>>())
}

fn light(doc: &Value, run: usize) -> &Value {
    let peptide = doc.get("runs").unwrap().at(run).unwrap();
    let peptide = peptide.get("peptides").unwrap().at(0).unwrap();
    peptide.get("versions").unwrap().at(0).unwrap()
}

fn number(v: &Value, k: &str) -> f64 {
    v.get(k).unwrap().f64().unwrap()
}

#[test]
fn srm_and_prm_runs_give_the_same_ratio() {
    let (list, srm, prm) = (at("list.csv"), at("sample.mzML"), at("prm.mzML"));
    let o = run(&["--targets", &list, &srm, &prm]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = parse(&o.stdout).unwrap();
    for (k, kind) in ["srm", "prm"].iter().enumerate() {
        let one = doc.get("runs").unwrap().at(k).unwrap();
        assert_eq!(one.get("kind").unwrap().str(), Some(*kind));
        assert!((number(light(&doc, k), "ratio") - 1.0).abs() < 0.02);
        assert!((number(light(&doc, k), "amount") - 50.0).abs() < 1.0);
    }
}

#[test]
fn calibration_runs_give_a_curve_and_the_csv_has_the_same_numbers() {
    let (list, levels) = (at("list.csv"), at("standards.csv"));
    let files = [at("level-10.mzML"), at("level-40.mzML"), at("sample.mzML")];
    let mut a = vec!["--targets", &list, "--standards", &levels];
    a.extend(files.iter().map(String::as_str));
    a.extend(["--set", "weight=1"]);
    let doc = parse(&run(&a).stdout).unwrap();
    assert!((number(light(&doc, 2), "amount") - 20.0).abs() < 1.0);
    assert_eq!(light(&doc, 2).get("range").unwrap().str(), Some("inside"));
    a.extend(["--format", "csv"]);
    let csv = String::from_utf8(run(&a).stdout).unwrap();
    assert_eq!(csv.lines().count(), 1 + 3 * 6);
    let amount = number(light(&doc, 2), "amount").to_string();
    let end = format!(",{amount},inside");
    assert_eq!(csv.lines().filter(|l| l.ends_with(&end)).count(), 3);
}

#[test]
fn a_wrong_request_has_its_exit_code() {
    let (list, srm) = (at("list.csv"), at("sample.mzML"));
    for (a, code) in [
        (vec![srm.as_str()], 2),
        (vec!["--targets", &list], 2),
        (vec!["--targets", &srm, &srm], 2),
        (vec!["--targets", &list, &srm, "--set", "min_sn"], 2),
        (vec!["--targets", &list, &srm, "--set", "min_sn=0"], 2),
        (vec!["--targets", &list, &srm, "--format", "xml"], 2),
        (vec!["--targets", &list, "no-such-file.mzML"], 4),
        (vec!["--targets", "no-such-list.csv", &srm], 4),
    ] {
        assert_eq!(run(&a).code, code, "{a:?}");
    }
}
