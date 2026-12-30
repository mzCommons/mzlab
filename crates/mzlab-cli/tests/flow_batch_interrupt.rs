//! Stop a real batch during the first index and check that the next process
//! can reuse it. A deadline exercises the same exit contract independently.

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn batch(out: &Path) -> Command {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/groups");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"));
    cmd.args(["--json", "flow", "batch"]);
    for time in [0, 10, 5] {
        for replicate in [1, 2] {
            cmd.arg(dir.join(format!("Air_t{time}_r{replicate}.mzML")));
        }
    }
    cmd.env_remove("MZLAB_CACHE")
        .args(["--workers", "1", "--out"])
        .arg(out);
    cmd
}

fn check_stop(out: &Path, result: Output, key: &str) {
    assert_eq!(result.status.code(), Some(9), "{result:?}");
    let reply: Value = serde_json::from_slice(&result.stdout).unwrap();
    let saved: Value = serde_json::from_slice(&fs::read(out.join("batch.json")).unwrap()).unwrap();
    assert_eq!(reply["schema"], "error/1");
    assert_eq!(reply["error_key"], key);
    assert_eq!(reply["report"], saved);
    assert_eq!(saved["groups"][0]["state"], "stopped");
    if let Ok(note) = fs::read(out.join("g1/run/cache/run.lock")) {
        assert!(note.is_empty());
    }
}

#[test]
fn a_deadline_still_stops_the_batch() {
    let dir = tempfile::tempdir().unwrap();
    let run = batch(dir.path())
        .args(["--max-runtime", "0.000001s"])
        .output()
        .unwrap();
    check_stop(dir.path(), run, "err.cli.timeout");
}

#[cfg(unix)]
#[test]
fn sigint_finishes_the_index_and_releases_the_batch_for_resume() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("interrupted");
    let run = out.join("g1/run");
    let index = "idx-Air_t0_r1.mzidx";
    let mut child = batch(&out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !run.join(index).exists() {
        if child.try_wait().unwrap().is_some() || start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("first index never appeared: {:?}", child.wait_with_output());
        }
        std::thread::yield_now();
    }
    let sent = Command::new("kill")
        .arg("-INT")
        .arg(child.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    let interrupted = child.wait_with_output().unwrap();
    let log = String::from_utf8_lossy(&interrupted.stderr);
    assert!(log.contains("cancelled"), "{log}");
    assert!(
        !log.contains("time limit") && !log.contains("err.cli.timeout"),
        "{log}"
    );
    check_stop(&out, interrupted, "err.flow.cancelled");
    assert!(fs::read(run.join("cache/run.lock")).unwrap().is_empty());
    let cache = fs::read(run.join("cache/index.json")).unwrap();
    let saved: Value = serde_json::from_slice(&cache).unwrap();
    let entries = saved["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["file"] == index));
    assert!(!run.join("idx-Air_t0_r2.mzidx").exists());

    let resumed = batch(&out).output().unwrap();
    assert!(resumed.status.success(), "{resumed:?}");
    let log = String::from_utf8_lossy(&resumed.stderr);
    assert!(!log.contains("did not end cleanly"), "{log}");
    assert!(
        log.lines()
            .any(|line| line.contains("index.mzidx (idx) item 1") && line.contains("reused")),
        "{log}"
    );
    let clean = dir.path().join("clean");
    let fresh = batch(&clean).output().unwrap();
    assert!(fresh.status.success(), "{fresh:?}");
    assert_eq!(
        fs::read(run.join("csv.csv")).unwrap(),
        fs::read(clean.join("g1/run/csv.csv")).unwrap()
    );
}
