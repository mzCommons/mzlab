//! `flow queue` on synthetic Q1 files: two studies end with two results, a job has the bytes of its own `flow batch` and takes the steps of the one before,
//! a job that fails does not stop the next, a mistake in the list runs nothing, a dry run writes nothing.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use super::super::tests::{dir, series};
use super::*;

/// A folder with the files of the series and `jobs.json` beside them.
fn folder(tag: &str, jobs: &str) -> std::path::PathBuf {
    let root = dir(tag);
    for (n, b) in series() {
        std::fs::write(root.join("data").join(n), &b).unwrap();
    }
    std::fs::write(
        root.join("data/jobs.json"),
        format!("{{\"jobs\":[{jobs}]}}"),
    )
    .unwrap();
    root
}

/// A job on every file of the series, with `more` arguments.
fn study(name: &str, more: &str) -> String {
    let files: Vec<String> = series().iter().map(|(n, _)| format!("\"{n}\"")).collect();
    format!(
        "{{\"name\":\"{name}\",\"args\":[{}{more}]}}",
        files.join(",")
    )
}

fn queue(root: &Path, extra: &[&str]) -> (u8, Value, Outcome) {
    let list = root.join("data/jobs.json").display().to_string();
    let out = root.join("q").display().to_string();
    let mut args = vec![list.as_str(), "--out", &out, "--json"];
    args.extend(extra);
    let o = run(args.into_iter().map(String::from).collect());
    let doc = parse(&o.stdout).unwrap_or(Value::Null);
    (o.code, doc, o)
}

fn of(doc: &Value, k: usize, key: &str) -> String {
    let job = doc.get("jobs").and_then(|j| j.at(k));
    let v = job.and_then(|j| j.get(key)).and_then(Value::str);
    v.unwrap_or("").to_string()
}

#[test]
fn two_studies_end_with_two_results_and_share_their_steps() {
    let jobs = [
        study("first", ""),
        study("tol", ",\"--vary\",\"gap.rt_tol=0.1,0.3\""),
    ];
    let root = folder("queue", &jobs.join(","));
    let (code, doc, o) = queue(&root, &[]);
    assert_eq!(code, 0, "{doc:?} {}", o.stderr);
    assert_eq!(
        (of(&doc, 0, "state"), of(&doc, 1, "state")),
        ("complete".into(), "complete".into())
    );
    assert_eq!(of(&doc, 0, "result"), "first/batch.json");
    assert_eq!(of(&doc, 1, "result"), "tol/sweep.json");
    let q = root.join("q");
    let kept = std::fs::read(q.join("queue.json")).unwrap();
    assert_eq!(kept, o.stdout);
    // the trials of the second job take what the first one computed
    let prov = std::fs::read(q.join("tol/gap.rt_tol=0.1/g1/run/prov.json")).unwrap();
    let prov = parse(&prov).unwrap();
    let Some(Value::Obj(steps)) = prov.get("activity") else {
        panic!("no activity");
    };
    let cached = |(_, a): &&(String, Value)| a.get("cached").and_then(Value::bool) == Some(true);
    assert!(steps.iter().filter(cached).count() > 0);
    // a job is the `flow batch` of its arguments
    let alone = root.join("alone").display().to_string();
    let mut args: Vec<String> = series()
        .iter()
        .map(|(n, _)| root.join("data").join(n).display().to_string())
        .collect();
    args.extend(["--out".into(), alone]);
    assert_eq!(super::super::run(args).code, 0);
    for f in [
        "batch.json",
        "g1/run/gap.mzfeat",
        "g1/run/csv.csv",
        "g1/run/plan.json",
    ] {
        let read = |d: &str| std::fs::read(root.join(d).join(f)).unwrap();
        assert_eq!(read("alone"), read("q/first"), "{f}");
    }
    // the same command again is the same answer
    let (again, _, second) = queue(&root, &[]);
    assert_eq!((again, second.stdout), (0, o.stdout));
}

#[test]
fn a_job_that_fails_does_not_stop_the_next() {
    let jobs = [
        "{\"name\":\"gone\",\"args\":[\"missing.mzML\"]}".to_string(),
        study("next", ""),
    ];
    let root = folder("queue_fail", &jobs.join(","));
    let (code, doc, _) = queue(&root, &[]);
    assert_eq!(code, 4, "{doc:?}");
    assert_eq!(of(&doc, 0, "state"), "error");
    assert!(of(&doc, 0, "error_key").starts_with("err."), "{doc:?}");
    assert_eq!(of(&doc, 1, "state"), "complete");
    assert!(root.join("q/next/batch.json").exists());
}

#[test]
fn a_mistake_in_the_list_runs_nothing() {
    for (k, jobs) in [
        format!("{},{}", study("a", ""), study("a", "")),
        study("Bad Name", ""),
        study("con", ""),
        study("lpt1", ""),
        study("a", ",\"--out\",\"elsewhere\""),
        study("a", ",\"--nonsense\""),
        "{\"name\":\"a\",\"args\":[\"../up.mzML\"]}".into(),
        "{\"name\":\"a\",\"args\":[\"/etc/hostname\"]}".into(),
        "{\"name\":\"a\"}".into(),
        // a key that would be dropped without a word
        "{\"name\":\"a\",\"args\":[\"x.mzML\"],\"sets\":[]}".into(),
        "{\"name\":\"a\",\"name\":\"b\",\"args\":[\"x.mzML\"]}".into(),
    ]
    .iter()
    .enumerate()
    {
        let root = folder(&format!("queue_bad{k}"), jobs);
        let (code, _, o) = queue(&root, &[]);
        assert_eq!(code, exit::USAGE, "{jobs}: {}", o.stderr);
        assert!(!root.join("q").exists(), "{jobs}");
    }
}

#[test]
fn a_dry_run_checks_every_job_and_writes_nothing() {
    let jobs = [
        study("first", ""),
        study("second", ",\"--set\",\"gap.rt_tol=0.3\""),
    ];
    let root = folder("queue_dry", &jobs.join(","));
    let (code, doc, o) = queue(&root, &["--dry-run"]);
    assert_eq!(code, 0, "{doc:?} {}", o.stderr);
    assert_eq!(
        (of(&doc, 0, "state"), of(&doc, 1, "state")),
        ("planned".into(), "planned".into())
    );
    assert!(!root.join("q").exists());
}

#[test]
fn a_job_of_the_command_line_joins_the_list_and_the_time_limit_stops() {
    let root = folder("queue_line", &study("first", ""));
    let file = root.join("data").join(series()[0].0).display().to_string();
    let job = format!(
        "{{\"name\":\"one\",\"args\":[{}]}}",
        jsonb::write(&Value::Str(file))
    );
    let (code, doc, o) = queue(&root, &["--job", &job]);
    assert_eq!(code, 0, "{doc:?} {}", o.stderr);
    assert_eq!(of(&doc, 1, "result"), "one/batch.json");
    let (code, doc, _) = queue(&root, &["--max-runtime", "0.000001s"]);
    assert_eq!(code, exit::TIMEOUT, "{doc:?}");
    assert_eq!(of(&doc, 0, "state"), "not processed");
}

#[test]
fn a_job_left_behind_is_named_in_the_message() {
    let gone = "{\"name\":\"gone\",\"args\":[\"missing.mzML\"]}";
    let root = folder("queue_said", gone);
    let (code, _, o) = queue(&root, &[]);
    assert_eq!(code, 4);
    assert!(
        o.stderr.starts_with("error: gone: error err."),
        "{}",
        o.stderr
    );
    // a group whose files all fail says why
    let root = folder("queue_why", &study("why", ",\"--set\",\"det.mz_tol=5\""));
    let (code, _, o) = queue(&root, &[]);
    assert_eq!(code, 1, "{}", o.stderr);
    assert!(o.stderr.contains("error: why: "), "{}", o.stderr);
    let trial = study("why", ",\"--vary\",\"det.mz_tol=5\"");
    let root = folder("sweep_why", &trial);
    let list = std::fs::read(root.join("data/jobs.json")).unwrap();
    let list = parse(&list).unwrap();
    let args = list
        .get("jobs")
        .and_then(|j| j.at(0))
        .and_then(|j| j.get("args"));
    let mut args: Vec<String> = args
        .map(Value::arr)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::str)
        .map(|a| {
            if a.ends_with(".mzML") {
                root.join("data").join(a).display().to_string()
            } else {
                a.into()
            }
        })
        .collect();
    args.extend(["--out".into(), root.join("s").display().to_string()]);
    let o = sweep::run(args);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(
        o.stderr.contains("/g1: failed (") && o.stderr.contains(" at det: err.flow.param.axis)"),
        "{}",
        o.stderr
    );
}

#[test]
fn a_folder_of_in_that_is_not_there_is_refused_and_a_byte_order_mark_is_read() {
    let root = folder("queue_in", &study("a", ""));
    let nowhere = root.join("nowhere").display().to_string();
    let (code, _, o) = queue(&root, &["--in", &nowhere]);
    assert_eq!(code, 4, "{}", o.stderr);
    assert!(!root.join("q").exists());
    let job = study("b", "");
    let alone = run(["--job", &job, "--in", &nowhere, "--dry-run"]
        .map(String::from)
        .to_vec());
    assert_eq!(alone.code, exit::USAGE, "{}", alone.stderr);
    let list = root.join("data/jobs.json");
    let mut marked = b"\xef\xbb\xbf".to_vec();
    marked.extend(std::fs::read(&list).unwrap());
    std::fs::write(&list, marked).unwrap();
    let (code, _, o) = queue(&root, &["--dry-run"]);
    assert_eq!(code, 0, "{}", o.stderr);
}
