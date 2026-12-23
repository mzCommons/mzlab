//! `mzlab-cli quant targets --ions` through the real binary on synthetic mzML files: the ion columns come last and every old byte is kept, the
//! method values come with `--set` and the scan type with `--scan-type`, the log holds the factor of each file with its evidence, a value without
//! `--ions` is a usage error (exit 2), and a file that gives no factor keeps its cells empty and says so on stderr.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml, sample, TARGETS};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_quant_ions_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("runs")).unwrap();
    std::fs::write(d.join("targets.csv"), TARGETS).unwrap();
    std::fs::write(d.join("runs/S_01.mzML"), mzml(&sample(), 1)).unwrap();
    d
}

fn cli(at: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(["quant", "targets", "--targets", "targets.csv", "runs"])
        .args(args)
        .current_dir(at)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

const SIM: [&str; 5] = ["--ions", "--scan-type", "sim", "--set", "dwell_ms=5"];

#[test]
fn the_ion_columns_come_last_and_the_old_bytes_are_kept() {
    let d = dir("columns");
    let off = cli(&d, &[]);
    let on = cli(&d, &SIM);
    assert_eq!(on.status.code(), Some(0), "{}", text(&on.stderr));
    let (off, on) = (text(&off.stdout), text(&on.stdout));
    let head = format!(
        "{},{}",
        mzlab_feat::quant_targets::HEADER,
        mzlab_feat::quant_targets::HEADER_IONS
    );
    assert_eq!(on.lines().next().unwrap(), head);
    for (a, b) in off.lines().zip(on.lines()) {
        assert!(b.starts_with(a), "{a} / {b}");
    }
    // every row carries the factor of its file (5 ms a point) and the scan type
    for l in on.lines().skip(1) {
        assert!(l.ends_with(",0.005,method,sim"), "{l}");
    }
    let clean = on
        .lines()
        .find(|l| l.starts_with("S_01.mzML,clean,"))
        .unwrap();
    assert!(
        clean.split(',').nth(16).unwrap().parse::<f64>().unwrap() > 0.0,
        "{clean}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn json_and_the_log_carry_the_factor_of_each_file_and_its_evidence() {
    let d = dir("json");
    let mut a = vec!["--json", "--log", "log.json"];
    a.extend(SIM);
    let o = cli(&d, &a);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let row = &doc["rows"][0];
    assert_eq!(row["ion_scan_type"], "sim");
    assert_eq!(row["ions_per_cps"], 0.005);
    let log = std::fs::read_to_string(d.join("log.json")).unwrap();
    let l: serde_json::Value = serde_json::from_str(&log).unwrap();
    assert_eq!(doc["log"], l);
    let g = &l["files"][0]["ion_scale"][0];
    assert_eq!(g["polarity"], "+");
    assert_eq!(g["ion_scale"]["source"], "method");
    assert_eq!(g["ion_scale"]["field"], "dwell_ms");
    assert_eq!(g["ion_scale_choice"]["scan_type_from"], "scan_type given");
    assert_eq!(l["params"]["dwell_ms"], 5.0);
    assert!(l["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["key"] == "ion_scale"));
    // the plan prints the same parameters and reads no data
    let mut p = vec!["--dry-run"];
    p.extend(SIM);
    let plan = cli(&d, &p);
    assert_eq!(plan.status.code(), Some(0));
    assert!(text(&plan.stdout)
        .contains("\"ions\":true,\"scan_type\":\"sim\",\"fill_ms\":null,\"dwell_ms\":5"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_scan_type_or_a_method_value_without_ions_is_a_usage_error() {
    let d = dir("usage");
    for a in [
        &["--scan-type", "ems"][..],
        &["--set", "fill_ms=5"],
        &["--ions", "--scan-type", "zzz"],
        &["--ions", "--set", "fill_ms=-1"],
    ] {
        let o = cli(&d, a);
        assert_eq!(o.status.code(), Some(2), "{a:?}: {}", text(&o.stderr));
    }
    let o = cli(&d, &["--scan-type", "ems"]);
    assert!(
        text(&o.stderr).contains("err.quant.targets.needsIons"),
        "{}",
        text(&o.stderr)
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// The synthetic baseline is continuous (no ion quantum) and no method value is given: no factor, empty cells, a warning, exit 0.
#[test]
fn a_file_with_no_factor_keeps_its_cells_empty_and_warns() {
    let d = dir("nofactor");
    let o = cli(&d, &["--ions"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stderr).contains("warn.quant.targets.noIonScale"),
        "{}",
        text(&o.stderr)
    );
    let out = text(&o.stdout);
    assert!(
        out.lines()
            .skip(1)
            .all(|l| l.ends_with(",,,,,,other") || l.ends_with(",,,,,other")),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&d);
}
