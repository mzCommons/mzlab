//! `--function` from the command line on an invented Waters file: the item, the plan and the index of the Flow, the cache, the refusals.
use std::path::{Path, PathBuf};

#[path = "../../mzlab-core/src/scantable/waters_fixture.rs"]
pub(crate) mod fixture;
use fixture::Waters;

const LOCKED: Waters = Waters {
    surveys: 60,
    every: 20,
    step: 0.013,
    energy: Some(6.0),
    reference: true,
    declared: false,
};
const MSE: Waters = Waters {
    every: 1,
    energy: Some(30.0),
    reference: false,
    ..LOCKED
};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-functions-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("lock.mzML"), LOCKED.mzml()).unwrap();
    std::fs::write(d.join("mse.mzML"), MSE.mzml()).unwrap();
    d
}

fn cli(args: &[&str]) -> (u8, String, String) {
    let o = crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn at(d: &Path, name: &str) -> String {
    d.join(name).to_string_lossy().into_owned()
}

#[test]
fn both_directions_and_the_automatic_reading() {
    let d = dir("both");
    let (lock, mse) = (at(&d, "lock.mzML"), at(&d, "mse.mzML"));
    let (_, plain, _) = cli(&["file", "items", &lock, "--json"]);
    assert!(
        plain.contains("\"mode\":\"LOCK\"") && !plain.contains("\"functions\""),
        "{plain}"
    );
    let (code, out, _) = cli(&["file", "items", &lock, "--function", "2=ms2", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"mode\":\"DIA\"") && out.contains("\"functions\":\"2=ms2\""),
        "{out}"
    );
    let (code, out, _) = cli(&[
        "file",
        "items",
        &mse,
        "--function",
        "mse.mzML:2=lock",
        "--json",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"acq_why\":{\"mode\":\"LOCK\",\"reason\":\"set_by_user\"}"),
        "{out}"
    );
    assert!(out.contains("\"functions\":\"2=lock\""), "{out}");
    // what the rule says already is no correction
    let (_, same, _) = cli(&["file", "items", &lock, "--function", "2=lock", "--json"]);
    assert_eq!(same, plain);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_cache_keeps_the_automatic_reading() {
    let d = dir("cache");
    let (lock, cache) = (at(&d, "lock.mzML"), at(&d, "cache"));
    let ask = |more: &[&str]| {
        cli(&[&["file", "items", &lock, "--cache", &cache, "--json"], more].concat()).1
    };
    let fixed = ask(&["--function", "2=ms2"]);
    let auto = ask(&[]);
    assert!(fixed.contains("\"mode\":\"DIA\"") && auto.contains("\"mode\":\"LOCK\""));
    assert_eq!(ask(&["--function", "2=ms2"]), fixed);
    assert_eq!(ask(&[]), auto);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_correction_that_reaches_nothing_is_an_error() {
    let d = dir("unused");
    let lock = at(&d, "lock.mzML");
    for (args, code, says) in [
        (
            vec!["file", "items", &lock, "--function", "other.mzML:2=ms2"],
            2,
            "was not used",
        ),
        (
            vec!["file", "items", &lock, "--function", "7=ms2"],
            5,
            "Function 7",
        ),
        (
            vec!["file", "items", &lock, "--function", "2=dia"],
            2,
            "2=dia",
        ),
        (
            vec!["file", "items", &lock, "--function"],
            2,
            "--function needs",
        ),
        (
            vec!["flow", "run", "plan.json", "--function", "2=ms2"],
            2,
            "from the plan",
        ),
    ] {
        let (c, _, err) = cli(&args);
        assert_eq!(c, code, "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// `flow auto` writes the reading in the plan, and `flow run` of that plan writes it in the index: the same index as the command line makes.
#[test]
fn the_plan_records_the_reading_and_the_run_follows_it() {
    let d = dir("flow");
    let (lock, plans, runs) = (at(&d, "lock.mzML"), at(&d, "plans"), at(&d, "run"));
    let (code, out, err) = cli(&[
        "flow",
        "auto",
        &lock,
        "--function",
        "2=ms2",
        "--out",
        &plans,
        "--json",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("\"acquisition\":\"dia\""), "{out}");
    let plan = at(&d, "plans/g1/mzflow.json");
    assert!(std::fs::read_to_string(&plan)
        .unwrap()
        .contains("\"functions\":\"2=ms2\""));
    let (code, out, err) = cli(&[
        "flow",
        "run",
        &plan,
        "--in",
        &at(&d, "plans/g1"),
        "--in",
        &d.to_string_lossy(),
        "--out",
        &runs,
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let mut found = Vec::new();
    let mut todo = vec![PathBuf::from(&runs)];
    while let Some(p) = todo.pop() {
        for e in std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()) {
            match (e.is_dir(), e.extension().is_some_and(|x| x == "mzidx")) {
                (true, _) => todo.push(e),
                (_, true) => found.push(e),
                _ => {}
            }
        }
    }
    assert!(!found.is_empty());
    for p in found {
        let ix = crate::open(&p).unwrap();
        assert!(ix.scans.iter().all(|s| !s.is_lock()), "{p:?}");
        assert_eq!(
            mzlab_core::functions::text(&mzlab_core::functions::corrections(&ix.run)),
            "2=ms2"
        );
    }
    std::fs::remove_dir_all(d).unwrap();
}
