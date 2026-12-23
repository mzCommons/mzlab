//! Integration tests for `mzlab-cli quant targets` continuing across good files when one fails in a batch (`#7584`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn cli() -> &'static str {
    env!("CARGO_BIN_EXE_mzlab-cli")
}

fn demo(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi")
        .join(name)
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_qt_bad_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_targets(dir: &Path) -> PathBuf {
    let t = dir.join("targets.csv");
    fs::write(&t, "id,mz,rt_min,rt_max\nT1,317.1643,0.0,60.0\n").unwrap();
    t
}

#[test]
fn quant_targets_finishes_good_files_when_one_is_damaged() {
    let dir = temp_dir("batch");
    let targets = write_targets(&dir);
    let g1 = dir.join("good1.mzML");
    let bad = dir.join("bad.mzML");
    let g2 = dir.join("good2.mzML");
    fs::copy(demo("FullScan-0min.mzML"), &g1).unwrap();
    fs::write(&bad, b"not an mzml file at all").unwrap();
    fs::copy(demo("FullScan-5min.mzML"), &g2).unwrap();

    // CSV mode: exit 1, good1 and good2 rows written, bad named on stderr
    let csv = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&g1, &bad, &g2])
        .output()
        .unwrap();
    assert_eq!(
        csv.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&csv.stderr)
    );
    let out = String::from_utf8_lossy(&csv.stdout);
    let err = String::from_utf8_lossy(&csv.stderr);
    assert!(
        out.contains("good1.mzML") && out.contains("good2.mzML"),
        "csv stdout: {out}"
    );
    assert!(
        !out.contains("bad.mzML"),
        "bad should not produce fake rows: {out}"
    );
    assert!(
        err.contains("bad.mzML") && err.contains("1 of 3 failed (2 integrated)"),
        "stderr: {err}"
    );

    // JSON mode with --out and --log: exit 1, both files written, failed[] lists bad.mzML
    let out_json = dir.join("report.json");
    let out_log = dir.join("run.log");
    let js = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&g1, &bad, &g2])
        .args(["--json", "--out"])
        .arg(&out_json)
        .arg("--log")
        .arg(&out_log)
        .output()
        .unwrap();
    assert_eq!(
        js.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&js.stderr)
    );
    let body = fs::read_to_string(&out_json).unwrap();
    assert!(body.contains("\"failed\""), "missing failed[]: {body}");
    assert!(
        body.contains("bad.mzML") && body.contains("good1.mzML") && body.contains("good2.mzML"),
        "{body}"
    );
    assert!(
        out_log.is_file(),
        "--log must still be written on partial batch failure"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quant_targets_single_bad_file_keeps_exit_4() {
    let dir = temp_dir("single");
    let targets = write_targets(&dir);
    let bad = dir.join("bad.mzML");
    fs::write(&bad, b"not an mzml file").unwrap();
    let res = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(
        res.status.code(),
        Some(4),
        "stderr: {}",
        String::from_utf8_lossy(&res.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quant_targets_all_good_has_exit_0_and_no_failed_key() {
    let dir = temp_dir("good");
    let targets = write_targets(&dir);
    let g1 = demo("FullScan-0min.mzML");
    let g2 = demo("FullScan-5min.mzML");
    let res = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&g1, &g2])
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(
        res.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&res.stderr)
    );
    let body = String::from_utf8_lossy(&res.stdout);
    assert!(!body.contains("\"failed\""), "unexpected failed[]: {body}");
    assert!(body.contains("FullScan-0min.mzML") && body.contains("FullScan-5min.mzML"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quant_targets_single_sample_flag_keeps_exit_2() {
    let dir = temp_dir("sample");
    let targets = write_targets(&dir);
    let g1 = demo("FullScan-0min.mzML");
    let g2 = demo("FullScan-5min.mzML");
    let res = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&g1, &g2])
        .args(["--sample", "99"])
        .output()
        .unwrap();
    assert_eq!(
        res.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&res.stderr)
    );
    let err = String::from_utf8_lossy(&res.stderr);
    assert!(err.contains("err.sample.single"), "stderr: {err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quant_targets_unwritable_out_keeps_exit_6_even_with_bad_file() {
    let dir = temp_dir("out6");
    let targets = write_targets(&dir);
    let g1 = dir.join("good1.mzML");
    let bad = dir.join("bad.mzML");
    fs::copy(demo("FullScan-0min.mzML"), &g1).unwrap();
    fs::write(&bad, b"not an mzml file").unwrap();
    let res = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&g1, &bad])
        .args(["--out"])
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(
        res.status.code(),
        Some(6),
        "stderr: {}",
        String::from_utf8_lossy(&res.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quant_targets_warns_and_tags_role_for_failed_blank_and_standard() {
    let dir = temp_dir("roles");
    let targets = write_targets(&dir);
    let good = dir.join("sample_ok.mzML");
    let bad_blank = dir.join("blank_bad.mzML");
    let bad_std = dir.join("std_bad.mzML");
    let bad_smp = dir.join("sample_bad.mzML");
    fs::copy(demo("FullScan-0min.mzML"), &good).unwrap();
    for p in [&bad_blank, &bad_std, &bad_smp] {
        fs::write(p, b"not an mzml file").unwrap();
    }
    let res = Command::new(cli())
        .args(["quant", "targets", "--targets"])
        .arg(&targets)
        .args([&good, &bad_blank, &bad_std, &bad_smp])
        .args([
            "--blank-pattern",
            "*blank*",
            "--standards",
            "*std*",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(1));
    let err = String::from_utf8_lossy(&res.stderr);
    let out = String::from_utf8_lossy(&res.stdout);
    assert!(
        err.contains("warning: blank blank_bad.mzML was not read: in_blank is checked without it"),
        "stderr: {err}"
    );
    assert!(
        err.contains(
            "warning: standard std_bad.mzML was not read: ion ratios are checked without it"
        ),
        "stderr: {err}"
    );
    assert!(
        !err.contains("sample_bad.mzML was not read"),
        "sample must not get blank/std warning: {err}"
    );
    assert!(
        out.contains("\"file\":\"blank_bad.mzML\"") && out.contains("\"role\":\"blank\""),
        "stdout: {out}"
    );
    assert!(
        out.contains("\"file\":\"std_bad.mzML\"") && out.contains("\"role\":\"standard\""),
        "stdout: {out}"
    );
    let smp_entry = out
        .split("\"sample_bad.mzML\"")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .unwrap_or("");
    assert!(
        !smp_entry.contains("\"role\""),
        "sample entry must not carry role: {smp_entry}"
    );
    let _ = fs::remove_dir_all(&dir);
}
