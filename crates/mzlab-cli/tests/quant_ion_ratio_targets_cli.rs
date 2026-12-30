//! `mzlab-cli quant ion-ratio --targets` through the real binary: the ratios of a target list on full scans of invented ions are those of
//! `quant targets`, the verdicts tell a wrong ratio, and a list or files that cannot give a ratio have their exit code.

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::json::{parse, Value};

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml, Ion};

const LIST: &str = "id,mz,rt_min,rt_max,role,compound\n\
main,201,4,6,quantifier,alphazine\nqual,151,4,6,qualifier,alphazine\n";

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_ratio_list_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for (name, qual) in [("s1", 60_000.0), ("s2", 60_000.0), ("off", 95_000.0)] {
        let ions = [Ion(151.0, 5.0, qual, 0.1), Ion(201.0, 5.0, 1e5, 0.1)];
        std::fs::write(d.join(format!("{name}.mzML")), mzml(&ions, 3)).unwrap();
    }
    std::fs::write(d.join("list.csv"), LIST).unwrap();
    d
}

fn cli(at: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"));
    let o = c.arg("quant").args(args).current_dir(at).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code(), text(&o.stdout), text(&o.stderr))
}

const RUN: [&str; 8] = [
    "ion-ratio",
    "s1.mzML",
    "s2.mzML",
    "off.mzML",
    "--standards",
    "s1.mzML,s2.mzML",
    "--targets",
    "list.csv",
];

#[test]
fn the_ratios_are_those_of_quant_targets() {
    let d = dir("same");
    let (code, csv, err) = cli(&d, &RUN);
    assert_eq!(code, Some(0), "{err}");
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), 4, "{csv}");
    assert_eq!(rows[1][..3], ["s1.mzML", "standard", "qual"]);
    assert_eq!(rows[1][6..], ["pass"; 3]);
    assert_eq!(rows[3][..3], ["off.mzML", "sample", "qual"]);
    assert_eq!(rows[3][6..], ["fail"; 3]);

    let mut args = vec!["targets", "--targets", "list.csv", "--standards", "s?.*"];
    args.extend(["s1.mzML", "s2.mzML", "off.mzML"]);
    let (code, table, err) = cli(&d, &args);
    assert_eq!(code, Some(0), "{err}");
    let last = table.lines().last().unwrap();
    // `quant targets` names the quantifier after the ratio
    let want = format!(
        "{},{},{},fail,fail,main",
        rows[3][3], rows[3][4], rows[3][5]
    );
    assert!(last.ends_with(&want), "{last} {want}");
}

#[test]
fn the_json_names_the_ions_and_keeps_the_keys_of_the_mrm_table() {
    let d = dir("json");
    let (code, json, err) = cli(&d, &[&RUN[..], &["--json"]].concat());
    assert_eq!(code, Some(0), "{err}");
    let v = parse(json.as_bytes()).unwrap();
    let t = v.get("table").unwrap();
    let ion = &t.get("ions").unwrap().arr()[0];
    let word = |k: &str| ion.get(k).and_then(Value::str).unwrap().to_string();
    assert_eq!(word("quantifier") + &word("compound"), "mainalphazine");
    let off = &t.get("rows").unwrap().arr()[2];
    let each = off.get("ratio_ok_each").and_then(|e| e.get("qual"));
    assert_eq!(
        each.and_then(|e| e.get("eu40")).and_then(Value::bool),
        Some(false)
    );
    for key in ["ratio_ref", "ratio_tol", "ratio_tol_eu", "ratio_tol_40"] {
        assert!(t.get(key).is_some(), "{key}");
    }
}

#[test]
fn a_list_without_a_pair_or_files_without_transitions_say_why() {
    let d = dir("bad");
    let (code, _, err) = cli(&d, &RUN[..6]);
    assert_eq!(code, Some(3));
    assert!(err.contains("--targets"), "{err}");
    std::fs::write(d.join("list.csv"), "id,mz,rt_min,rt_max\na,201,4,6\n").unwrap();
    assert_eq!(cli(&d, &RUN).0, Some(2));
    std::fs::write(d.join("list.csv"), LIST.replace("alphazine\nq", "\nq")).unwrap();
    assert_eq!(cli(&d, &RUN).0, Some(4));
    let both = [&RUN[..], &["--rt-tol", "0.2"]].concat();
    assert_eq!(cli(&d, &both).0, Some(2));
}
