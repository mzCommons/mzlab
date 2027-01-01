//! `--lock-mass off` from the command line on an invented Waters UNIFI package: the m/z, the item, the cache, the plan and the index of the Flow, the refusals.
use std::path::{Path, PathBuf};

#[path = "../../mzlab-lettori/tests/common_uep/mod.rs"]
mod common_uep;
use common_uep::{injection, package, Ending};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-lock-mass-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let one = injection("one", "2024/01/31 10:20:30.0000000 EUROPE/ROME");
    std::fs::write(d.join("run.uep"), package(&[one], Ending::Index)).unwrap();
    d
}

fn cli(args: &[&str]) -> (u8, String, String) {
    let o = crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn at(d: &Path, name: &str) -> String {
    d.join(name).to_string_lossy().into_owned()
}

const OFF: [&str; 2] = ["--lock-mass", "off"];

/// The first m/z of the mzML made from the package that is of the sample: the reference, whose masses never change, comes before it.
fn first_mz(d: &Path, more: &[&str]) -> f64 {
    let (run, to) = (at(d, "run.uep"), at(d, "mzml"));
    let _ = std::fs::remove_dir_all(&to);
    let ask = ["file", "convert", &run, "--out", &to];
    let (code, said, err) = cli(&[&ask, more].concat());
    assert_eq!(code, 0, "{said}{err}");
    let made = std::fs::read_dir(&to).unwrap().flatten().map(|e| e.path());
    let mut made = made.filter(|p| p.extension().is_some_and(|x| x == "mzML"));
    let path = made.next().unwrap();
    let b = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&b);
    let is_off = more.last() == Some(&"off");
    assert_eq!(
        text.contains("name=\"lock mass correction\" value=\"off\""),
        is_off
    );
    let mzml = path.to_string_lossy();
    let ask = ["spectrum", "get", &mzml, "--rt", "0.25", "--ms-level", "1"];
    let (code, csv, err) = cli(&[&ask[..], &["--format", "csv"]].concat());
    assert_eq!(code, 0, "{csv}{err}");
    let mut numbers = csv
        .lines()
        .filter_map(|l| l.split(',').next()?.parse().ok());
    numbers.next().unwrap()
}

#[test]
fn the_masses_are_the_measured_ones() {
    let d = dir("mz");
    let (on, off) = (first_mz(&d, &[]), first_mz(&d, &OFF));
    let ppm = (off / on - 1.0) * 1e6;
    assert!((100.0..200.0).contains(&ppm), "{on} {off} {ppm}");
    // twice is refused like any other flag that takes one value (#10540)
    let run = at(&d, "run.uep");
    let (code, _, err) = cli(&[
        "file",
        "items",
        &run,
        "--lock-mass",
        "off",
        "--lock-mass",
        "on",
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--lock-mass is given twice"), "{err}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_item_says_it_and_the_cache_keeps_both() {
    let d = dir("cache");
    let (run, cache) = (at(&d, "run.uep"), at(&d, "cache"));
    let ask = |more: &[&str]| {
        let (code, out, err) =
            cli(&[&["file", "items", &run, "--cache", &cache, "--json"], more].concat());
        assert_eq!(code, 0, "{out}{err}");
        out
    };
    let (off, on) = (ask(&OFF), ask(&[]));
    assert!(off.contains("\"lock_mass\":\"off\""), "{off}");
    assert!(on.contains("\"lock_mass\":\"applied\""), "{on}");
    assert_eq!((ask(&OFF), ask(&[])), (off, on));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_flag_that_reaches_nothing_is_an_error() {
    let d = dir("unused");
    let mut bare = injection("one", "");
    bare.table.clear();
    bare.functions.retain(|f| !f.lock);
    let plain = at(&d, "plain.uep");
    std::fs::write(&plain, package(&[bare], Ending::Index)).unwrap();
    for (args, says) in [
        (
            vec!["file", "items", &plain, OFF[0], OFF[1]],
            "was not used",
        ),
        (vec!["file", "items", &plain, OFF[0]], "needs on or off"),
        (
            vec!["flow", "run", "p.json", OFF[0], OFF[1]],
            "from the plan",
        ),
    ] {
        let (c, _, err) = cli(&args);
        assert_eq!(c, 2, "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// `flow auto` writes the choice in the plan, and `flow run` of that plan builds the index as the command line does.
#[test]
fn the_plan_records_the_choice_and_the_run_follows_it() {
    let d = dir("flow");
    let (run, plans, runs) = (at(&d, "run.uep"), at(&d, "plans"), at(&d, "run"));
    let auto = ["flow", "auto", &run, OFF[0], OFF[1], "--out", &plans];
    let (code, out, err) = cli(&auto);
    assert_eq!(code, 0, "{out}{err}");
    let plan = at(&d, "plans/g1/mzflow.json");
    let text = std::fs::read_to_string(&plan).unwrap();
    assert!(text.contains("\"lock_mass\":\"off\""), "{text}");
    let (group, data) = (at(&d, "plans/g1"), d.to_string_lossy().into_owned());
    // what the later steps make of so short a run is not looked at: the index is
    let (_, out, err) = cli(&[
        "flow", "run", &plan, "--in", &group, "--in", &data, "--out", &runs,
    ]);
    // the automatic plan writes the mzML of the file first: it holds the choice, and so does each index made from the package itself
    let mut found = 0;
    let mut todo = vec![PathBuf::from(&runs)];
    while let Some(p) = todo.pop() {
        for e in std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()) {
            if e.is_dir() {
                todo.push(e);
            } else if e.extension().is_some_and(|x| x == "mzML") {
                let text = String::from_utf8_lossy(&std::fs::read(&e).unwrap()).into_owned();
                assert!(text.contains("name=\"lock mass correction\" value=\"off\""));
                found += 1;
            }
        }
    }
    assert!(found > 0, "{out}{err}");
    std::fs::remove_dir_all(d).unwrap();
}

/// An index step on the package itself: one file of two keeps its correction.
#[test]
fn a_step_leaves_it_out_of_the_file_it_names() {
    let d = dir("step");
    std::fs::copy(d.join("run.uep"), d.join("other.uep")).unwrap();
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"run.uep","type":"raw"},{"name":"other.uep","type":"raw"}],
      "steps":[{"id":"idx","step":"index.mzidx@1","in":{"source":["file:run.uep","file:other.uep"]},"params":{"lock_mass":"other.uep:off"}}]}"#;
    std::fs::write(d.join("plan.json"), plan).unwrap();
    let (plan, data, runs) = (at(&d, "plan.json"), at(&d, ""), at(&d, "run"));
    let (code, out, err) = cli(&["flow", "run", &plan, "--in", &data, "--out", &runs]);
    assert_eq!(code, 0, "{out}{err}");
    let mut states = Vec::new();
    let mut todo = vec![PathBuf::from(&runs)];
    while let Some(p) = todo.pop() {
        for e in std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()) {
            if e.is_dir() {
                todo.push(e);
            } else if e.extension().is_some_and(|x| x == "mzidx") {
                states.push(mzlab_core::lock_mass::of_run(&crate::open(&e).unwrap().run));
            }
        }
    }
    states.sort_unstable();
    assert_eq!(states, [Some("applied"), Some("off")]);
    std::fs::remove_dir_all(d).unwrap();
}
