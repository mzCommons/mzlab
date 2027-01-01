//! `flow batch` on synthetic Q1 files (`crate::tests::mzml`): a corrupt file leaves the group partial, a retry does only the missing work, one file gives the
//! same table schema, the answer does not depend on the workers, the time limit stops and a second run resumes. The facts are given by hand so that a file
//! that `file info` cannot read still reaches the run, where its job fails.

use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::flow::auto::Facts;
use mzlab_core::json::{self, Value};

use super::args::{args_of, Args};
use super::run_with;
use crate::tests::mzml;

pub(super) fn facts(name: &str, bytes: &[u8]) -> Facts {
    Facts {
        name: name.into(),
        sha256: sha256_hex(bytes),
        bytes: Some(bytes.len() as u64),
        kind: "mzml".into(),
        acquisition: "full".into(),
        resolution: "lr".into(),
        polarity: vec![1],
        lc: "inst".into(),
        mixed: false,
        windows_ok: false,
        samples: 1,
        sample: String::new(),
        container: String::new(),
        lock_mass: String::new(),
        functions: String::new(),
        role: String::new(),
        time_min: None,
        polarity_from: String::new(),
        acquired: String::new(),
    }
}

#[path = "flow_batch_lists_tests.rs"]
mod lists;
#[path = "flow_batch_mrm_tests.rs"]
mod mrm;
#[path = "flow_batch_origin_tests.rs"]
mod origin;
#[path = "flow_batch_plan_tests.rs"]
mod own;
#[path = "flow_batch_polarity_tests.rs"]
mod polarity;
#[path = "flow_batch_rows_tests.rs"]
mod rows;
#[path = "flow_batch_suspects_tests.rs"]
mod suspects;
#[path = "flow_batch_tp_tests.rs"]
mod tp;

pub(super) fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_batch_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("data")).unwrap();
    d
}

fn good(t: f64) -> Vec<u8> {
    mzml(t)
}

fn args(out: &Path, extra: &[&str]) -> Args {
    let mut v = vec![
        "x.mzML".to_string(),
        "--out".into(),
        out.display().to_string(),
    ];
    v.extend(extra.iter().map(|s| s.to_string()));
    args_of(v).unwrap()
}

/// Writes the files under `root/data`, runs the batch into `root/<out>` and returns the code and `batch.json`.
pub(super) fn batch(
    root: &Path,
    files: &[(&str, Vec<u8>)],
    out: &str,
    extra: &[&str],
) -> (u8, Value) {
    batch_of(root, files, "full", out, extra)
}

/// `batch` on files of one `acquisition`.
fn batch_of(
    root: &Path,
    files: &[(&str, Vec<u8>)],
    acquisition: &str,
    out: &str,
    extra: &[&str],
) -> (u8, Value) {
    let mut all = Vec::new();
    for (n, b) in files {
        let p = root.join("data").join(n);
        std::fs::write(&p, b).unwrap();
        let acquisition = acquisition.to_string();
        let f = Facts {
            acquisition,
            ..facts(n, b)
        };
        all.push((p, f));
    }
    let o = run_with(args(&root.join(out), extra), all, Vec::new());
    let text = std::fs::read(root.join(out).join("batch.json")).unwrap();
    (o.code, json::parse(&text).unwrap())
}

fn group(doc: &Value) -> &Value {
    &doc.get("groups").unwrap().arr()[0]
}

fn state_of<'a>(g: &'a Value, file: &str) -> &'a str {
    let f = g
        .get("files")
        .unwrap()
        .arr()
        .iter()
        .find(|f| f.get("file").and_then(Value::str) == Some(file))
        .unwrap();
    f.get("state").and_then(Value::str).unwrap()
}

pub(super) fn series() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("blank_1.mzML", good(0.0)),
        ("s_t10.mzML", good(10.0)),
        ("s_t30.mzML", good(30.0)),
    ]
}

fn csv(root: &Path, out: &str) -> String {
    std::fs::read_to_string(root.join(out).join("g1/run/csv.csv")).unwrap()
}

#[test]
fn a_corrupt_file_leaves_the_group_partial_with_the_table_of_the_others() {
    let root = dir("partial");
    let mut files = series();
    files.push(("s_t05.mzML", vec![7u8; 4000]));
    let (code, doc) = batch(&root, &files, "out", &[]);
    assert_eq!(code, 1);
    let g = group(&doc);
    assert_eq!(g.get("state").and_then(Value::str), Some("partial"));
    assert_eq!(state_of(g, "s_t05.mzML"), "error");
    assert_eq!(state_of(g, "s_t10.mzML"), "done");
    let bad = &g
        .get("files")
        .unwrap()
        .arr()
        .iter()
        .find(|f| f.get("state").and_then(Value::str) == Some("error"))
        .unwrap();
    // bytes that are no XML stop the first step that reads the file: it writes no empty sample for the index to refuse
    assert_eq!(bad.get("step").and_then(Value::str), Some("cen"));
    assert!(bad
        .get("error_key")
        .and_then(Value::str)
        .unwrap()
        .starts_with("err.file."));
    let table = g.get("table").unwrap();
    assert_eq!(table.get("files").and_then(Value::f64), Some(3.0));
    let text = csv(&root, "out");
    assert!(
        text.contains("s_t10") && text.contains("blank_1") && !text.contains("s_t05"),
        "{text}"
    );
    let totals = doc.get("totals").unwrap();
    assert_eq!(totals.get("error").and_then(Value::f64), Some(1.0));
    // what a retry will do is told: the file from its step on, then the alignment and what reads it
    let retry = g.get("retry").unwrap();
    assert_eq!(retry.get("files").unwrap().arr().len(), 1);
    let then: Vec<&str> = retry
        .get("then")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert!(then.contains(&"ali") && then.contains(&"csv"), "{then:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_retry_does_only_the_missing_work_and_the_alignment_it_changes() {
    let root = dir("retry");
    let mut files = series();
    files.push(("s_t05.mzML", vec![7u8; 4000]));
    let (_, first) = batch(&root, &files, "out", &[]);
    assert_eq!(
        group(&first).get("state").and_then(Value::str),
        Some("partial")
    );
    let det = root.join("out/g1/run/det-s_t10.mzfeatf");
    let before = std::fs::metadata(&det).unwrap().modified().unwrap();
    let table_before = std::fs::read(root.join("out/g1/run/gap.mzfeat")).unwrap();
    // the file is copied again
    files.pop();
    files.push(("s_t05.mzML", good(5.0)));
    let (code, second) = batch(&root, &files, "out", &[]);
    assert_eq!(code, 0, "{second:?}");
    let g = group(&second);
    assert_eq!(g.get("state").and_then(Value::str), Some("complete"));
    assert_eq!(
        g.get("table").unwrap().get("files").and_then(Value::f64),
        Some(4.0)
    );
    assert_eq!(
        std::fs::metadata(&det).unwrap().modified().unwrap(),
        before,
        "a finished file was done again"
    );
    assert_ne!(
        std::fs::read(root.join("out/g1/run/gap.mzfeat")).unwrap(),
        table_before
    );
    assert!(csv(&root, "out").contains("s_t05"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reopening_a_finished_batch_recomputes_nothing_and_says_the_same() {
    let root = dir("again");
    let (_, first) = batch(&root, &series(), "out", &[]);
    let table = std::fs::read(root.join("out/g1/run/gap.mzfeat")).unwrap();
    let prov = std::fs::read_to_string(root.join("out/g1/run/prov.json")).unwrap();
    let (code, second) = batch(&root, &series(), "out", &[]);
    assert_eq!(code, 0);
    assert_eq!(
        std::fs::read(root.join("out/g1/run/gap.mzfeat")).unwrap(),
        table
    );
    let again = std::fs::read_to_string(root.join("out/g1/run/prov.json")).unwrap();
    assert!(!prov.contains("\"cached\":true"), "the first run computed");
    assert!(
        again.contains("\"cached\":true") && !again.contains("\"cached\":false"),
        "{again}"
    );
    let g = |d: &Value| {
        let mut o = json::Out::default();
        json::write_value(&mut o, group(d));
        o.0
    };
    assert_eq!(g(&first), g(&second));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_file_gives_the_same_columns_without_rt_correction() {
    let root = dir("one");
    let (code, one) = batch(&root, &[("s_t10.mzML", good(10.0))], "one", &[]);
    assert_eq!(code, 0);
    let t = group(&one).get("table").unwrap();
    assert_eq!(t.get("one_file"), Some(&Value::Bool(true)));
    assert_eq!(
        t.get("rt_correction").and_then(Value::str),
        Some("none: one file")
    );
    let (_, many) = batch(&root, &series(), "many", &[]);
    let head = |out: &str| csv(&root, out).lines().next().unwrap().to_string();
    let cols = |h: &str| -> Vec<String> {
        h.split(',')
            .map(|c| c.split(':').next_back().unwrap().to_string())
            .collect()
    };
    // the same kinds of column, one sample against three
    let (one, many_h) = (cols(&head("one")), cols(&head("many")));
    assert!(many_h.starts_with(&one[..6]), "{one:?} {many_h:?}");
    assert_eq!(one.len() + 2 * 3, many_h.len());
    assert_eq!(
        group(&many).get("state").and_then(Value::str),
        Some("complete")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_files_do_not_depend_on_the_number_of_workers() {
    let root = dir("workers");
    let mut files = series();
    files.push(("s_t05.mzML", vec![7u8; 4000]));
    batch(&root, &files, "w1", &["--workers", "1"]);
    batch(&root, &files, "w4", &["--workers", "4"]);
    for f in ["gap.mzfeat", "csv.csv"] {
        let (a, b) = (
            std::fs::read(root.join("w1/g1/run").join(f)).unwrap(),
            std::fs::read(root.join("w4/g1/run").join(f)).unwrap(),
        );
        assert_eq!(a, b, "{f}");
    }
    let strip = |out: &str| {
        let t = std::fs::read_to_string(root.join(out).join("batch.json")).unwrap();
        let k = t.find("\"preflight\"").unwrap();
        let end = t[k..].find("}}").unwrap() + k + 2;
        format!("{}{}", &t[..k], &t[end..])
    };
    assert_eq!(strip("w1"), strip("w4"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_time_limit_stops_new_jobs_and_the_next_run_resumes() {
    let root = dir("limit");
    let (code, stopped) = batch(&root, &series(), "out", &["--max-runtime", "1s"]);
    // the limit counts from the start of the batch: on a fast machine the run may finish whole
    if code == 9 {
        let g = group(&stopped);
        assert_eq!(g.get("state").and_then(Value::str), Some("stopped"));
        assert_eq!(state_of(g, "s_t10.mzML"), "not processed");
        let (code, done) = batch(&root, &series(), "out", &[]);
        assert_eq!(code, 0);
        assert_eq!(
            group(&done).get("state").and_then(Value::str),
            Some("complete")
        );
    } else {
        assert_eq!(code, 0);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_cell_says_its_unit_and_the_algorithm_of_its_area() {
    let root = dir("cells");
    let (_, doc) = batch(&root, &series(), "out", &["--set", "det.area_from=xic"]);
    let cells = group(&doc).get("cells").unwrap();
    assert_eq!(cells.get("unit").and_then(Value::str), Some("counts x s"));
    assert_eq!(cells.get("area_from").and_then(Value::str), Some("xic"));
    assert_eq!(cells.get("area_base").and_then(Value::str), Some("foot"));
    assert!(cells
        .get("bounds")
        .and_then(Value::str)
        .unwrap()
        .contains("minutes"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_dry_run_writes_nothing_and_names_the_budget() {
    let root = dir("dry");
    let all: Vec<_> = series()
        .into_iter()
        .map(|(n, b)| (root.join("data").join(n), facts(n, &b)))
        .collect();
    let o = run_with(
        args(&root.join("out"), &["--dry-run", "--json"]),
        all,
        Vec::new(),
    );
    assert_eq!(o.code, 0);
    assert!(!root.join("out").exists());
    let doc = json::parse(&o.stdout).unwrap();
    let g = group(&doc);
    assert_eq!(g.get("state").and_then(Value::str), Some("planned"));
    assert!(
        g.get("preflight")
            .unwrap()
            .get("budget_mb")
            .and_then(Value::f64)
            .unwrap()
            > 0.0
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_output_folder_preserves_json_usage_errors() {
    for command in ["batch", "sweep"] {
        let mut args = vec!["flow", command, "sample.mzML", "--dry-run"];
        if command == "sweep" {
            args.extend(["--vary", "gap.rt_tol=0.1,0.3"]);
        }
        args.extend(["--out", "--json"]);
        let words: Vec<_> = args.into_iter().map(String::from).collect();
        let result = crate::execute(&words);
        assert_eq!(result.code, crate::exit::USAGE, "{command}");
        let error = json::parse(&result.stdout).unwrap();
        assert_eq!(
            error.get("error_key").and_then(Value::str),
            Some("err.cli.usage")
        );
        assert!(error
            .get("message")
            .and_then(Value::str)
            .unwrap()
            .contains("--out"));
    }
}
