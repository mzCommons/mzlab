//! `flow sweep` on synthetic Q1 files: a trial has the bytes of `flow batch` with its values, what two trials share is computed once, a value added later
//! computes only its own steps, a wrong value stops before the start, a dry run writes nothing.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use super::super::tests::{batch, dir, facts, series};
use super::*;

fn sweep(root: &Path, out: &str, extra: &[&str]) -> (u8, Value, Outcome) {
    let mut files = Vec::new();
    for (n, b) in series() {
        let p = root.join("data").join(n);
        std::fs::write(&p, &b).unwrap();
        files.push((p, facts(n, &b)));
    }
    let to = root.join(out).display().to_string();
    let mut args = vec!["x.mzML", "--out", &to, "--json"];
    args.extend(extra);
    let own = own_of(args.into_iter().map(String::from).collect()).unwrap();
    let base = args_of(own.rest.clone()).unwrap();
    let o = run_with(own, base, (files, Vec::new()));
    let doc = parse(&o.stdout).unwrap_or(Value::Null);
    (o.code, doc, o)
}

/// The jobs of a trial that ran and the ones taken again.
fn jobs(root: &Path, trial: &str) -> (usize, usize) {
    let p = root.join(trial).join("g1/run/prov.json");
    let doc = parse(&std::fs::read(p).unwrap()).unwrap();
    let Some(Value::Obj(jobs)) = doc.get("activity") else {
        panic!("no activity");
    };
    let cached = |(_, a): &&(String, Value)| a.get("cached").and_then(Value::bool) == Some(true);
    let reused = jobs.iter().filter(cached).count();
    (jobs.len() - reused, reused)
}

fn number(v: &Value, path: &[&str]) -> f64 {
    let end = path.iter().try_fold(v, |v, k| match k.parse() {
        Ok(i) => v.at(i),
        Err(_) => v.get(k),
    });
    end.and_then(Value::f64).unwrap()
}

#[test]
fn a_trial_is_the_batch_with_its_values_and_shared_steps_run_once() {
    let root = dir("sweep");
    let (code, doc, _) = sweep(&root, "s", &["--vary", "gap.rt_tol=0.1,0.3"]);
    assert_eq!(code, 0, "{doc:?}");
    let s = root.join("s");
    let (first, _) = jobs(&s, "gap.rt_tol=0.1");
    let (ran, reused) = jobs(&s, "gap.rt_tol=0.3");
    // the filling and the export run again, every step before them is taken
    assert!(ran == 2 && reused == first - 2, "{first} {ran} {reused}");
    for v in ["0.1", "0.3"] {
        let set = format!("gap.rt_tol={v}");
        let (code, _) = batch(&root, &series(), v, &["--set", &set]);
        assert_eq!(code, 0);
        for f in ["gap.mzfeat", "ali.mzfeat", "csv.csv", "plan.json"] {
            let read = |d: &Path| std::fs::read(d.join("g1/run").join(f)).unwrap();
            assert_eq!(read(&s.join(&set)), read(&root.join(v)), "{set} {f}");
        }
    }
    let rows = number(&doc, &["trials", "0", "groups", "0", "features"]);
    assert!(rows > 0.0);
    let steps = |k| number(&doc, &["steps", k]);
    assert!(steps("different") < steps("total"));
    let text = std::fs::read_to_string(s.join("compare/g1.csv")).unwrap();
    assert_eq!(
        text.lines().count() as f64 - 1.0,
        number(&doc, &["groups", "0", "features", "total"])
    );
    assert_eq!(
        std::fs::read_to_string(s.join("sweep.csv"))
            .unwrap()
            .lines()
            .count(),
        3
    );
    // the page gives the document and the points of each trial, and gets the bytes of the command
    let mut trials = Vec::new();
    for v in ["0.1", "0.3"] {
        let t = s.join(format!("gap.rt_tol={v}"));
        let batch = std::fs::read_to_string(t.join("batch.json")).unwrap();
        let rows = of_run(&t.join("g1"), &Request::default()).unwrap();
        let points = mzlab_feat::flow_sweep::points_json(&rows.points());
        trials.push(format!(
            "{{\"doc\":{batch},\"tables\":{{\"g1\":{points}}}}}"
        ));
    }
    let page = format!(
        "{{\"vary\":[\"gap.rt_tol=0.1,0.3\"],\"max\":9,\"steps\":[{},{}],\"trials\":[{}]}}",
        steps("total"),
        steps("different"),
        trials.join(",")
    );
    let page = mzlab_feat::flow_sweep::from_page(&page).unwrap();
    let disk = |f: &str| std::fs::read_to_string(s.join(f)).unwrap();
    assert_eq!(page.json, disk("sweep.json"));
    assert_eq!(page.files.len(), 2);
    for (path, text) in &page.files {
        assert_eq!(*text, disk(path), "{path}");
    }
    // a value added in front takes the shared steps too, and the finished trials are not done again
    let (code, more, _) = sweep(&root, "s", &["--vary", "gap.rt_tol=0.05,0.1,0.3"]);
    assert_eq!(code, 0);
    assert_eq!(jobs(&s, "gap.rt_tol=0.05").0, ran);
    assert_eq!(jobs(&s, "gap.rt_tol=0.3").0, 0);
    assert_eq!(more.get("trials").unwrap().arr().len(), 3);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_later_run_in_a_trial_does_not_change_the_others() {
    let root = dir("sweep_apart");
    sweep(&root, "s", &["--vary", "gap.rt_tol=0.1,0.3"]);
    let other = root.join("s/gap.rt_tol=0.3/g1/run");
    let read = |f: &str| std::fs::read(other.join(f)).unwrap();
    let before: Vec<_> = ["det-s_t10.mzfeatf", "ali.mzfeat", "gap.mzfeat"]
        .map(read)
        .into();
    let (code, _) = batch(
        &root,
        &series(),
        "s/gap.rt_tol=0.1",
        &["--set", "det.min_height=1e4"],
    );
    assert_eq!(code, 0);
    let after: Vec<_> = ["det-s_t10.mzfeatf", "ali.mzfeat", "gap.mzfeat"]
        .map(read)
        .into();
    assert!(before == after);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_higher_threshold_leaves_fewer_rows_and_auto_is_the_plan() {
    let root = dir("sweep_height");
    let (code, doc, _) = sweep(&root, "s", &["--vary", "det.min_height=auto,1e9"]);
    let rows = |t: &str| number(&doc, &["trials", t, "groups", "0", "features"]);
    assert_eq!(code, 0, "{doc:?}");
    assert!(rows("0") > 0.0 && rows("1") == 0.0);
    assert_eq!(number(&doc, &["groups", "0", "features", "in_all"]), 0.0);
    assert!(root.join("s/base/batch.json").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_wrong_value_stops_before_the_first_trial_and_a_dry_run_writes_nothing() {
    let root = dir("sweep_wrong");
    let (code, _, o) = sweep(&root, "s", &["--vary", "det.min_height=1,abc"]);
    assert!(code != 0 && !root.join("s").exists(), "{:?}", o.stderr);
    let (code, _, _) = sweep(&root, "s", &["--vary", "det.nothing=1,2"]);
    assert!(code != 0 && !root.join("s").exists());
    let (code, _, _) = sweep(&root, "s", &["--vary", "det.min_height=-5,1"]);
    assert!(
        code == exit::INTEGRITY && !root.join("s").exists(),
        "{code}"
    );
    // the refusal names the parameter and its value, once for the values that share a problem
    let (code, _, o) = sweep(&root, "s", &["--vary", "det.algorithm=a/b", "--dry-run"]);
    assert_eq!(code, exit::INTEGRITY);
    let want = "err.flow.algorithm.unknown at det (algorithm=a/b)";
    assert_eq!(o.stderr.matches(want).count(), 1, "{}", o.stderr);
    assert_eq!(o.error.unwrap().key, "err.flow.check");
    let dry = [
        "--vary",
        "ali.rt_gap=0.1:0.3:0.1",
        "--vary",
        "gap.rt_tol=0.1,0.2",
        "--dry-run",
    ];
    let (code, doc, _) = sweep(&root, "s", &dry);
    assert!(code == 0 && !root.join("s").exists());
    assert_eq!(doc.get("trials").unwrap().arr().len(), 6);
    let one = [&dry[..], &["--one-at-a-time"]].concat();
    assert_eq!(
        sweep(&root, "s", &one).1.get("trials").unwrap().arr().len(),
        6
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_time_limit_stops_the_sweep_and_the_next_one_resumes() {
    let root = dir("sweep_limit");
    let vary = ["--vary", "gap.rt_tol=0.1,0.3"];
    let (code, doc, _) = sweep(
        &root,
        "s",
        &[&vary[..], &["--max-runtime", "0.001s"]].concat(),
    );
    assert_eq!(code, 9, "{doc:?}");
    assert!(!root.join("s/gap.rt_tol=0.3").exists());
    assert_eq!(sweep(&root, "s", &vary).0, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_arguments_say_what_is_wrong() {
    let err = |a: &[&str]| {
        own_of(a.iter().map(|s| s.to_string()).collect())
            .err()
            .unwrap()
    };
    assert!(err(&["a.mzML"]).contains("--vary"));
    assert!(err(&["a.mzML", "--vary", "det.x"]).contains("expected"));
    assert!(err(&["a.mzML", "--vary", "det.x=1", "--plan", "g1=p"]).contains("--plan"));
    assert!(err(&["a.mzML", "--vary", "det.x=1", "--match-ppm", "0"]).contains("positive"));
    let both = ["a.mzML", "--set", "det.x=5", "--vary", "det.x=1,2"];
    assert!(err(&both).contains("in --vary too"));
    // one at a time, `--set` is the value of the trials that vary something else
    let one = [&both[..], &["--one-at-a-time"]].concat();
    assert!(own_of(one.iter().map(|s| s.to_string()).collect()).is_ok());
}
