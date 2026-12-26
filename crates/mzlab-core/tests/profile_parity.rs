//! `/api/spectrum` and `/api/spectra` on PROFILE files answer from the index like `api.dispatch` (`tools/profile_reference.py`, two synthetic
//! profile files): the differences peaks, the differences padded line, numbers within 1e-9; the requests Python refuses are Python's here too (`None`).
//! Skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead). `MZLAB_PROFILE_DIR` = a folder already written by the script.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

#[path = "shared/json_same.rs"]
mod json_same;

use json_same::differences;
use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::idxread::Index;
use mzlab_core::routes::{Query, Routes};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn profile_spectra_like_python() {
    let ready = std::env::var("MZLAB_PROFILE_DIR").ok().map(PathBuf::from);
    let out = ready.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("mzlab-profile-{}", std::process::id()))
    });
    let run = match ready {
        Some(_) => Command::new("true").output(),
        None => Command::new("python3")
            .current_dir(root())
            .arg("tools/profile_reference.py")
            .arg(&out)
            .output(),
    };
    if !matches!(&run, Ok(o) if o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "the reference did not run: {run:?}"
        );
        eprintln!("python3/numpy not available: test skipped");
        return;
    }
    let cases: Vec<Value> =
        serde_json::from_slice(&std::fs::read(out.join("profilo.json")).unwrap()).unwrap();
    let mut routes: Vec<Routes<std::fs::File>> = (0..2)
        .map(|i| {
            let p = out.join(format!("s{i}.mzidx"));
            Routes::new(
                Index::open(
                    std::fs::File::open(&p).unwrap(),
                    std::fs::metadata(&p).unwrap().len(),
                )
                .unwrap(),
            )
        })
        .collect();
    let (mut bad, mut compared) = (Vec::new(), 0);
    for c in &cases {
        let (k, path, query) = (
            c["k"].as_u64().unwrap() as usize,
            c["path"].as_str().unwrap(),
            c["query"].as_str().unwrap(),
        );
        let t = std::time::Instant::now();
        let got = routes[k].handle(path, &Query::parse(query)).unwrap();
        eprintln!(
            "k={k} {path}?{query}: rust {:.1} ms, python {:.1} ms",
            t.elapsed().as_secs_f64() * 1e3,
            c["py_s"].as_f64().unwrap_or(f64::NAN) * 1e3
        );
        if c["status"] != 200 {
            if got.is_some() {
                bad.push(format!(
                    "k={k} {path}?{query}: Python refuses, Rust answers"
                ));
            }
            continue;
        }
        let Some(got) = got else {
            bad.push(format!("k={k} {path}?{query}: Rust gave it to Python"));
            continue;
        };
        let before = bad.len();
        compared += differences(
            "",
            &serde_json::from_str(&got).unwrap(),
            &c["result"],
            &mut bad,
        );
        bad[before..]
            .iter_mut()
            .for_each(|b| *b = format!("k={k} {path}?{query}: {b}"));
    }
    assert!(compared > 10_000, "only {compared} values compared");
    assert!(
        bad.is_empty(),
        "{} differences:\n{}",
        bad.len(),
        bad.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}
