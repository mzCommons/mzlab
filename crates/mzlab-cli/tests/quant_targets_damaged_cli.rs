//! `quant targets` on a file that is cut: the rows read stay, a window past the cut is `na` and not `absent`, the answer names the file with the
//! counts of `file info`, and the exit code is 3 for any number of workers. Whole files give the old answer.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mzlab_core::json::{parse, Value};

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml, sample};

/// The clean ion of `sample` at 5 min, and a window near the end of the 10 min run.
const LIST: &str = "id,mz,rt_min,rt_max\nclean,200,4,6\nlate,200,9,9.8\n";

fn cli(args: &[&str], at: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .current_dir(at)
        .output()
        .unwrap()
}

/// A folder with the whole file, the same one cut after three quarters of its bytes, and the target list.
fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_quant_damaged_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let whole = mzml(&sample(), 1);
    std::fs::write(d.join("cut.mzML"), &whole[..whole.len() * 3 / 4]).unwrap();
    std::fs::write(d.join("whole.mzML"), whole).unwrap();
    std::fs::write(d.join("t.csv"), LIST).unwrap();
    d
}

fn answer(o: &Output) -> Value {
    parse(&o.stdout).unwrap_or_else(|e| panic!("{e:?}: {}", String::from_utf8_lossy(&o.stderr)))
}

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::str).unwrap_or("")
}

#[test]
fn a_cut_file_is_named_and_its_missing_windows_are_not_absent() {
    let d = dir("mixed");
    let run = |workers: &str| {
        cli(
            &[
                "quant",
                "targets",
                "--targets",
                "t.csv",
                "cut.mzML",
                "whole.mzML",
                "--json",
                "--workers",
                workers,
            ],
            &d,
        )
    };
    let o = run("1");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(3), "{err}");
    assert!(err.contains("cut.mzML"), "{err}");
    let v = answer(&o);
    let state = |file: &str, id: &str| {
        let r = v.get("rows").unwrap().arr().iter();
        let r = r
            .clone()
            .find(|r| word(r, "file") == file && word(r, "id") == id);
        let r = r.unwrap();
        (word(r, "flag").to_string(), word(r, "state").to_string())
    };
    assert_eq!(state("cut.mzML", "clean").1, "detected");
    assert_eq!(
        state("cut.mzML", "late"),
        ("no_scans".to_string(), "na".to_string())
    );
    assert_ne!(state("whole.mzML", "late").1, "na");
    // one entry, for the cut file, with the counts and the cause of `file info`
    let partial = v.get("partial").unwrap().arr();
    assert_eq!(partial.len(), 1);
    assert_eq!(word(&partial[0], "file"), "cut.mzML");
    let info = cli(&["file", "info", "cut.mzML", "--json"], &d);
    let said = String::from_utf8_lossy(&info.stdout).into_owned();
    let raw = String::from_utf8_lossy(&o.stdout).into_owned();
    let mine = raw
        .split("\"partial\":[{\"file\":\"cut.mzML\",")
        .nth(1)
        .unwrap();
    let mine = mine.split('}').next().unwrap();
    assert!(said.contains(mine), "{mine} is not in {said}");
    // the same bytes and the same exit when the files are read on two threads
    let two = run("2");
    assert_eq!((two.status.code(), &two.stdout), (Some(3), &o.stdout));
}

#[test]
fn a_whole_file_has_no_partial_and_a_text_that_is_no_mzml_is_named() {
    let d = dir("whole");
    let o = cli(
        &[
            "quant",
            "targets",
            "--targets",
            "t.csv",
            "whole.mzML",
            "--json",
        ],
        &d,
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(answer(&o).get("partial").is_none());
    std::fs::write(d.join("note.mzML"), "not a run\n").unwrap();
    let o = cli(
        &[
            "quant",
            "targets",
            "--targets",
            "t.csv",
            "note.mzML",
            "whole.mzML",
        ],
        &d,
    );
    // the other file is still measured (exit 1, quant_targets_bad_file.rs); alone, the text stops the run
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("note.mzML"));
    let rows = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(rows.contains("whole.mzML") && !rows.contains("note.mzML"));
    let o = cli(&["quant", "targets", "--targets", "t.csv", "note.mzML"], &d);
    assert_eq!(o.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&o.stderr).contains("note.mzML"));
}
