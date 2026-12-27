//! Tests for `mzlab-cli flow missing` artifact lookup on multi-sample containers, case-colliding inputs, and single-file runs (#8835).

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::json::{parse, Value};

use super::FileRoots;
use crate::flow_run_tests::{fixture, flow_run, p};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_flow_why_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn named_wiff(src: &Path, name: &str, names: &str) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/wiff_grande.py"))
        .arg(src)
        .args(["--name", name, "--samples", "2"])
        .args(["--scans", "12", "--points", "40", "--names", names])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 missing"
        );
        eprintln!("skipped: python3 not available");
    }
    ok
}

fn flow_missing(args: &[&str]) -> crate::Outcome {
    let mut a = vec!["flow".to_string(), "missing".to_string()];
    a.extend(args.iter().map(|x| x.to_string()));
    crate::execute(&a)
}

fn missing_list(doc: &Value) -> Vec<&str> {
    doc.get("missing")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect()
}

#[test]
fn file_roots_maps_multisample_labels_inputs_and_case_collisions() {
    let dir = temp_dir("roots");
    let plan = r#"{"format":"mzflow/2","inputs":[
        {"name":"run.wiff@1","type":"raw"},
        {"name":"run.wiff@2","type":"raw"},
        {"name":"t0.mzML","type":"raw"},
        {"name":"A.mzML","type":"raw"},
        {"name":"a.mzML","type":"raw"},
        {"name":"same.wiff","type":"raw"},
        {"name":"same.mzML","type":"raw"}
    ],"steps":[]}"#;
    let parsed_plan = mzlab_core::flow::parse(plan.as_bytes()).unwrap();
    let expected_roots = mzlab_core::flow::file_roots(&parsed_plan);
    let prov = r#"{"schema":"prov/1","entity":{
        "file:run.wiff@1":{"sha256":"0","bytes":1,"type":"raw","label":"t0.wiff"},
        "file:run.wiff@2":{"sha256":"1","bytes":1,"type":"raw","label":"t60.wiff"},
        "file:same.wiff":{"sha256":"2","bytes":1,"type":"raw","label":"dup.wiff"},
        "file:same.mzML":{"sha256":"3","bytes":1,"type":"raw","label":"dup.mzML"}
    },"activity":{}}"#;
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    std::fs::write(dir.join("prov.json"), prov).unwrap();

    let roots = FileRoots::load(&dir);
    // Exact mapped names return only their mapped root, never falling back to a colliding bare stem.
    assert_eq!(roots.candidates("t0.wiff"), vec!["run-1"]);
    assert_eq!(roots.candidates("t60.wiff"), vec!["run-2"]);
    assert_eq!(roots.candidates("t0.mzML"), vec!["t0"]);
    assert_eq!(roots.candidates("t60"), vec!["run-2"]);
    assert_eq!(roots.candidates("run.wiff@2"), vec!["run-2"]);
    assert_eq!(roots.candidates("A.mzML"), vec![expected_roots[3].clone()]);
    assert_eq!(roots.candidates("a.mzML"), vec![expected_roots[4].clone()]);
    assert_ne!(expected_roots[3], expected_roots[4]);
    // Colliding/ambiguous stems (`t0` between `t0.wiff` and `t0.mzML`, `dup` between `same.*`) stay empty.
    assert!(roots.candidates("t0").is_empty());
    assert!(roots.candidates("dup").is_empty());
    // When the mapped index is removed, an unrelated colliding `idx-t0.mzidx` must not be picked.
    std::fs::write(dir.join("idx-t0.mzidx"), b"unrelated").unwrap();
    assert!(
        super::find_artifact(&dir, &roots.candidates("t0.wiff"), |s| [
            format!("idx-{s}.mzidx"),
            format!("{s}.mzidx")
        ])
        .is_none()
    );
    // Truly unmapped names still fall back to their bare stem.
    assert_eq!(roots.candidates("unmapped.mzML"), vec!["unmapped"]);

    let empty = temp_dir("empty");
    assert_eq!(
        FileRoots::load(&empty).candidates("s_t000.mzML"),
        vec!["s_t000"]
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&empty);
}

#[test]
fn two_sample_wiff_flow_missing_finds_index_and_detections() {
    let dir = temp_dir("wiff");
    let src = dir.join("in");
    std::fs::create_dir_all(&src).unwrap();
    if !named_wiff(&src, "run", "t0,t60") {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    // wiff_riferimento.py v2 expected_scan scales raw 60000 to ~1.00e9 (max bin) / ~4.39e9 (9-bin sum).
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"run.wiff@1","type":"raw"},{"name":"run.wiff@2","type":"raw"}],"steps":[
        {"id":"imp","step":"import.raw@1","in":{"files":["file:run.wiff@1","file:run.wiff@2"]}},
        {"id":"idx","step":"index.mzidx@1","in":{"source":["imp.raw"]}},
        {"id":"est","step":"features.estimate@1","in":{"index":["idx.index"]}},
        {"id":"det","step":"features.detect@3","in":{"index":["idx.index"]},"params":{"floor":10000000000.0,"min_height":20000000000.0}},
        {"id":"ali","step":"features.align@1","in":{"peaks":["det.peaks"]}},
        {"id":"gap","step":"features.gapfill@1","in":{"table":"ali.table","index":["idx.index"]}}]}"#;
    let plan_path = dir.join("plan.json");
    let out = dir.join("out");
    std::fs::write(&plan_path, plan).unwrap();
    let run = flow_run(&[p(&plan_path), "--in", p(&src), "--out", p(&out)]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    for f in [
        "idx-run-1.mzidx",
        "idx-run-2.mzidx",
        "det-run-1.mzfeatf",
        "det-run-2.mzfeatf",
        "est-run-1.json",
        "est-run-2.json",
    ] {
        assert!(out.join(f).is_file(), "missing {f}");
    }

    let sig = flow_missing(&[p(&out), "--mz", "229.08", "--da", "0.5", "--json"]);
    assert_eq!(sig.code, 0, "{}", sig.stderr);
    let doc = parse(&sig.stdout).unwrap();
    assert_eq!(
        doc.get("schema").and_then(Value::str),
        Some("why-missing/1")
    );
    assert_eq!(
        doc.get("case").and_then(Value::str),
        Some("below_floor"),
        "{}",
        String::from_utf8_lossy(&sig.stdout)
    );
    assert!(missing_list(&doc).is_empty(), "{:?}", missing_list(&doc));

    let none = flow_missing(&[p(&out), "--mz", "350.0", "--da", "0.5", "--json"]);
    assert_eq!(none.code, 0, "{}", none.stderr);
    let doc_none = parse(&none.stdout).unwrap();
    assert_eq!(
        doc_none.get("case").and_then(Value::str),
        Some("no_signal"),
        "{}",
        String::from_utf8_lossy(&none.stdout)
    );
    assert!(
        missing_list(&doc_none).is_empty(),
        "{:?}",
        missing_list(&doc_none)
    );

    // Removing the mapped indexes must not fall back to unrelated colliding bare-stem indexes.
    std::fs::copy(out.join("idx-run-1.mzidx"), out.join("idx-t0.mzidx")).unwrap();
    std::fs::copy(out.join("idx-run-2.mzidx"), out.join("idx-t60.mzidx")).unwrap();
    std::fs::remove_file(out.join("idx-run-1.mzidx")).unwrap();
    std::fs::remove_file(out.join("idx-run-2.mzidx")).unwrap();
    let gone = flow_missing(&[p(&out), "--mz", "229.08", "--da", "0.5", "--json"]);
    assert_eq!(gone.code, 0, "{}", gone.stderr);
    let doc_gone = parse(&gone.stdout).unwrap();
    assert_eq!(
        doc_gone.get("case").and_then(Value::str),
        Some("undecided"),
        "{}",
        String::from_utf8_lossy(&gone.stdout)
    );
    assert!(
        missing_list(&doc_gone).contains(&"index"),
        "{:?}",
        missing_list(&doc_gone)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn single_file_mzml_flow_missing_keeps_working() {
    let (dir, _) = fixture("why_single");
    let out = dir.join("out");
    let run = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("data")),
        "--out",
        p(&out),
    ]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let res = flow_missing(&[p(&out), "--mz", "350.0", "--da", "0.5", "--json"]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    let doc = parse(&res.stdout).unwrap();
    assert_eq!(doc.get("case").and_then(Value::str), Some("no_signal"));
    assert!(missing_list(&doc).is_empty(), "{:?}", missing_list(&doc));
    let _ = std::fs::remove_dir_all(&dir);
}
