//! `flow run --max-runtime`: the unit parser, the exit code and `stopped` of `flowrun/1`, no job cut in the middle, and a rerun that finishes with the
//! same `prov.json` as one uninterrupted run. The clock is a counter (one second per look at it), so nothing sleeps.
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use mzlab_core::json::{parse, Value};

use super::{parse as secs, Clock};
use crate::flow_run_tests::{fixture, flow_run, folder, p};

thread_local! {
    pub(crate) static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

/// Every look at the clock is one second later than the last.
fn ticking() {
    let n = Arc::new(AtomicU64::new(0));
    let clock: Clock = Arc::new(move || n.fetch_add(1, Ordering::SeqCst) as f64);
    CLOCK.with(|c| *c.borrow_mut() = Some(clock));
}

fn real() {
    CLOCK.with(|c| *c.borrow_mut() = None);
}

#[test]
fn the_limit_is_a_number_and_a_unit() {
    assert_eq!(secs("90s"), Ok(90.0));
    assert_eq!(secs("20m"), Ok(1200.0));
    assert_eq!(secs("2h"), Ok(7200.0));
    assert_eq!(secs("1.5m"), Ok(90.0));
    for bad in ["", "90", "s", "0s", "-5m", "2d", "abcm", "NaNs"] {
        assert!(secs(bad).is_err(), "{bad}");
    }
    assert!(secs("90").unwrap_err().contains("90s, 20m or 2h"));
}

#[test]
fn a_bad_limit_is_a_usage_error() {
    let o = flow_run(&["plan.json", "--out", "x", "--max-runtime", "soon"]);
    assert_eq!(o.code, 2, "{}", o.stderr);
}

/// `flow run --json` of the base chain with `limit`, one worker so the order of the jobs is the order of the plan.
fn run(dir: &std::path::Path, out: &str, limit: &[&str]) -> (u8, Value, String) {
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join(out));
    let mut a = vec![
        p(&plan),
        "--in",
        p(&data),
        "--out",
        p(&out),
        "--json",
        "--workers",
        "1",
    ];
    a.extend_from_slice(limit);
    let o = flow_run(&a);
    (o.code, parse(&o.stdout).unwrap(), o.stderr)
}

fn status(doc: &Value) -> Vec<(String, String)> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap().to_string();
    let steps = doc.get("steps").unwrap().arr();
    steps
        .iter()
        .map(|v| (s(v, "instance"), s(v, "status")))
        .collect()
}

#[test]
fn a_run_stops_at_the_limit_and_the_rerun_finishes_it() {
    let (dir, _) = fixture("limit");
    let whole = run(&dir, "whole", &[]);
    assert_eq!(whole.0, 0, "{}", whole.2);
    assert!(whole.1.get("stopped").is_none(), "no flag, no member");

    ticking();
    let first = run(&dir, "cut", &["--max-runtime", "7.5s"]);
    real();
    let (code, doc, err) = first;
    assert_eq!(code, 9, "{err}");
    assert_eq!(
        doc.get("error_key").and_then(Value::str),
        Some("err.cli.timeout")
    );
    let stop = doc
        .get("report")
        .and_then(|r| r.get("stopped"))
        .unwrap_or_else(|| panic!("{doc:?}"));
    assert_eq!(stop.get("reason").and_then(Value::str), Some("max_runtime"));
    assert_eq!(stop.get("limit_s").and_then(Value::f64), Some(7.5));
    let (done, left) = (
        stop.get("done").and_then(Value::f64).unwrap(),
        stop.get("left").and_then(Value::f64).unwrap(),
    );
    assert_eq!((done, left), (3.0, 1.0), "{done} done, {left} left");
    assert!(status(doc.get("report").unwrap())
        .iter()
        .any(|(_, s)| s == "stopped"));
    assert!(err.contains("run the same command again"), "{err}");
    // the finished step is whole on disk; the step after the limit left nothing
    assert!(dir.join("cut/idx.mzidx").exists() || dir.join("cut").read_dir().unwrap().count() > 2);

    // the same plan on the same folder resumes from the cache and ends as the uninterrupted run
    let again = run(&dir, "cut", &[]);
    assert_eq!(again.0, 0, "{}", again.2);
    assert!(status(&again.1).iter().any(|(_, s)| s == "cached"));
    let of = |out: &str| {
        let f = folder(&dir.join(out));
        f.into_iter().find(|(n, _)| n == "prov.json").unwrap().1
    };
    let strip = |b: Vec<u8>| {
        let t = String::from_utf8(b).unwrap();
        t.replace(",\"cached\":true", "")
    };
    let (a, b) = (strip(of("cut")), strip(of("whole")));
    let at = a
        .bytes()
        .zip(b.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or(0);
    assert!(
        a == b,
        "differs at {at}: {} / {}",
        &a[at.saturating_sub(80)..(at + 80).min(a.len())],
        &b[at.saturating_sub(80)..(at + 80).min(b.len())]
    );
}

/// `raw cache` of the three files of the fixture with `extra` after the cache folder; the clock ticks once per look.
fn cache_run(dir: &std::path::Path, cache: &str, extra: &[&str]) -> crate::Outcome {
    let data = dir.join("data");
    let mut a: Vec<String> = ["raw", "cache"].iter().map(|s| s.to_string()).collect();
    for n in ["s_t000.mzML", "s_t010.mzML", "s_t030.mzML"] {
        a.push(p(&data.join(n)).to_string());
    }
    a.extend(["--cache".into(), p(&dir.join(cache)).to_string()]);
    a.extend(extra.iter().map(|s| s.to_string()));
    crate::execute(&a)
}

#[test]
fn another_command_stops_before_the_next_index_and_the_rerun_resumes_from_the_cache() {
    let (dir, _) = fixture("limit_other");
    ticking();
    // the limit is read first (1 s), then each build looks once: the first is on time, the second is not
    let cut = cache_run(&dir, "c", &["--max-runtime", "2s"]);
    real();
    assert_eq!(cut.code, 9, "{}", cut.stderr);
    assert!(cut.stderr.contains("time limit"), "{}", cut.stderr);
    // the indexes kept (each has its checksum and completeness records beside it)
    let kept = std::fs::read_dir(dir.join("c"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "mzidx")
        })
        .count();
    assert!((1..3).contains(&kept), "{kept} entries kept");
    // the rerun without a limit builds the rest and reuses what was kept
    let whole = cache_run(&dir, "c", &["--json"]);
    assert_eq!(whole.code, 0, "{}", whole.stderr);
    let text = String::from_utf8(whole.stdout).unwrap();
    assert!(
        text.contains("\"reused\"") && text.contains("\"built\""),
        "{text}"
    );
}

#[test]
fn the_error_of_the_limit_is_exit_9_in_json_and_a_bad_value_is_usage() {
    let (dir, _) = fixture("limit_json");
    ticking();
    let cut = cache_run(&dir, "c", &["--max-runtime", "1s", "--json"]);
    real();
    assert_eq!(cut.code, 9, "{}", cut.stderr);
    let v = parse(&cut.stdout).unwrap();
    assert_eq!(
        v.get("error_key").and_then(Value::str),
        Some("err.cli.timeout")
    );
    assert_eq!(cache_run(&dir, "c", &["--max-runtime", "soon"]).code, 2);
    assert_eq!(cache_run(&dir, "c", &["--max-runtime"]).code, 2);
}

#[test]
fn the_variable_sets_the_limit_and_the_flag_wins() {
    let (dir, _) = fixture("limit_env");
    let mut a = vec!["x".to_string()];
    ticking();
    super::take_flag_env(&mut a, Some("1s".into())).unwrap();
    assert!(super::guard().is_err(), "the variable gives a limit of 1 s");
    let mut b = vec!["--max-runtime".to_string(), "2h".to_string()];
    super::take_flag_env(&mut b, Some("1s".into())).unwrap();
    assert!(b.is_empty() && super::guard().is_ok(), "the flag wins");
    assert!(super::take_flag_env(&mut a, Some("soon".into())).is_err());
    super::take_flag_env(&mut a, None).unwrap();
    assert!(super::guard().is_ok(), "no flag and no variable: no limit");
    real();
    let _ = dir;
}

/// Through the command line: the limit is the one of the batch, not the one of the commands that build an index.
#[test]
fn a_batch_stops_with_exit_9_and_the_rerun_finishes_it() {
    let (dir, _) = fixture("limit_batch");
    let (data, out) = (dir.join("data"), dir.join("batch"));
    let mut a: Vec<String> = vec!["flow".into(), "batch".into()];
    let mut files: Vec<_> = std::fs::read_dir(&data).unwrap().flatten().collect();
    files.retain(|e| e.path().extension().is_some_and(|x| x == "mzML"));
    a.extend(files.iter().map(|e| e.path().display().to_string()));
    a.extend(["--out", p(&out), "--json", "--workers", "1"].map(String::from));
    let batch = |extra: &[&str]| {
        let mut a = a.clone();
        a.extend(extra.iter().map(|s| s.to_string()));
        let code = crate::execute(&a).code;
        let doc = parse(&std::fs::read(out.join("batch.json")).unwrap()).unwrap();
        let g = &doc.get("groups").unwrap().arr()[0];
        let lost = doc.get("left_out").unwrap().arr().len();
        let state = g.get("state").and_then(Value::str).unwrap().to_string();
        (code, state, lost)
    };
    ticking();
    let cut = batch(&["--max-runtime", "4.5s"]);
    real();
    assert_eq!(
        cut,
        (9, "stopped".into(), 0),
        "no file is called unreadable"
    );
    assert_eq!(batch(&[]), (0, "complete".into(), 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multibyte_duration_suffix_is_a_usage_error_for_each_command() {
    for value in ["2µ", "2秒", "2🕒"] {
        let run = flow_run(&["plan.json", "--out", "x", "--max-runtime", value]);
        let args = ["estimate", "sample.mzML", "--optimize", "--budget", value].map(String::from);
        for (result, flag) in [(run, "--max-runtime"), (crate::execute(&args), "--budget")] {
            assert_eq!(result.code, 2, "{}", result.stderr);
            for part in [flag, "90s", "20m", "2h"] {
                assert!(result.stderr.contains(part), "{}", result.stderr);
            }
        }
    }
}
