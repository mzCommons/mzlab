//! `--suspects FILE`: the HR groups search the lists in their table, the table itself stays the same, a group that cannot search them says so. The names are invented.

use std::path::Path;

use mzlab_core::flow::auto::{compile, Facts, Library, Options};
use mzlab_core::flow::Ref;
use mzlab_core::json::{self, Value};

use super::{csv, dir, group};

/// The input ports of a step with what each one reads.
type Ports = Vec<(String, Vec<String>)>;

/// What `screen.suspects` reads in the plan of one file of this kind.
fn read_by(acq: &str, res: &str, sets: &[&str]) -> (Option<Ports>, bool) {
    let opts = Options {
        suspects: vec![Library {
            name: "list.csv".into(),
            ..Library::default()
        }],
        sets: sets.iter().map(|s| s.to_string()).collect(),
        ..Options::default()
    };
    let file = Facts {
        name: "a.mzML".into(),
        acquisition: acq.into(),
        resolution: res.into(),
        polarity: vec![1],
        samples: 1,
        ..Facts::default()
    };
    let a = compile(&[file], &opts, &crate::flow::steps()).unwrap();
    let g = &a.groups[0];
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    let said = g.notes.iter().any(|n| n.contains("suspect list is not"));
    let step = g.plan.steps.iter().find(|s| s.step == "screen.suspects");
    let name = |r: &Ref| match r {
        Ref::File(n) => format!("file:{n}"),
        Ref::Out { instance, port } => format!("{instance}.{port}"),
    };
    let ports = |s: &mzlab_core::flow::Instance| {
        let one = |(p, r): &(String, Vec<Ref>)| (p.clone(), r.iter().map(name).collect());
        s.ins.iter().map(one).collect()
    };
    (step.map(ports), said)
}

#[test]
fn a_high_resolution_group_searches_the_list_and_the_others_say_that_they_do_not() {
    let list = ("suspects".to_string(), vec!["file:list.csv".to_string()]);
    let (full, said) = read_by("full", "hr", &[]);
    let full = full.unwrap();
    let samples = ("samples".to_string(), vec!["file:samples.json".to_string()]);
    assert!(!said && full.len() == 3 && full.contains(&list), "{full:?}");
    assert!(full.contains(&samples), "{full:?}");
    let formulas = ("formulas".to_string(), vec!["frm.formulas".to_string()]);
    let (with, _) = read_by("full", "hr", &["frm.tol_ppm=5"]);
    assert!(with.unwrap().contains(&formulas));
    let (nominal, said) = read_by("full", "lr", &[]);
    assert!(nominal.is_none() && said);
}

/// `flow batch` on the two high-resolution example files.
pub(super) fn examples(root: &Path, out: &str, extra: &[&str]) -> (u8, Value) {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let path = |n: &str| files.join(n).display().to_string();
    let mut all = vec![path("HRMS-0min.mzML"), path("HRMS-10min.mzML")];
    all.extend(["--json".into(), "--out".into()]);
    all.push(root.join(out).display().to_string());
    all.extend(extra.iter().map(|s| s.to_string()));
    let o = super::super::run(all);
    (o.code, json::parse(&o.stdout).unwrap())
}

#[test]
fn a_batch_finds_the_suspect_of_a_row_and_keeps_the_table() {
    let root = dir("suspects");
    let (code, _) = examples(&root, "plain", &[]);
    assert_eq!(code, 0);
    let table = csv(&root, "plain");
    let mut lines = table.lines();
    let at = lines.next().unwrap().split(',').position(|c| c == "mz");
    let row = lines.next().unwrap().split(',').nth(at.unwrap());
    let mz: f64 = row.unwrap().parse().unwrap();
    let list = root.join("list.csv");
    let rows = format!(
        "name,inchikey,mass\nAlpha,AAAAAAAAAAAAAA,{}\nAbsent,BBBBBBBBBBBBBB,1999.9\n",
        mz - 1.007276
    );
    std::fs::write(&list, rows).unwrap();
    let given = ["--suspects", list.to_str().unwrap()];
    let (code, doc) = examples(&root, "out", &given);
    assert_eq!(code, 0, "{doc:?}");
    assert_eq!(csv(&root, "out"), table);
    let text = std::fs::read(root.join("out/g1/run/sus.json")).unwrap();
    let screen = json::parse(&text).unwrap();
    let hits = screen.get("hits").unwrap().arr();
    let named = |h: &Value| {
        let first = &h.get("candidates").unwrap().arr()[0];
        first.get("name").and_then(Value::str) == Some("Alpha")
    };
    assert!(!hits.is_empty() && hits.iter().all(named), "{hits:?}");
    // a list that cannot be read takes nothing else away
    std::fs::write(&list, "no,known,column\n1,2,3\n").unwrap();
    let (code, doc) = examples(&root, "bad", &given);
    let state = group(&doc).get("state").and_then(Value::str);
    assert_eq!((code, state), (1, Some("partial")), "{doc:?}");
    assert_eq!(csv(&root, "bad"), table);
    let _ = std::fs::remove_dir_all(&root);
}
