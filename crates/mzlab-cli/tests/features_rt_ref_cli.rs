//! `mzlab-cli features --rt-ref MZ@RT[:S]` through the real binary on three synthetic runs, the last two later (0.3 min; 0.8 where the drift must be
//! beyond what the default RT map corrects): the shift of each file
//! groups the late peaks with the early ones, the report and stderr carry the shift and its evidence, the dry run measures it from the indexes,
//! a bad value is exit 2, and without the flag nothing changes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml, Ion};

/// The internal reference (m/z 400.0 at 2.0 min) and three other ions, all strong and narrow.
fn ions(late: f64) -> Vec<Ion> {
    [(400.0, 2.0), (250.1, 4.0), (310.2, 6.0), (455.3, 7.5)]
        .iter()
        .map(|&(mz, rt)| Ion(mz, rt + late, 5e6, 0.05))
        .collect()
}

fn series(tag: &str) -> PathBuf {
    series_late(tag, 0.3)
}

fn series_late(tag: &str, late: f64) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_feat_rtref_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for (k, late) in [0.0, late, late].into_iter().enumerate() {
        let f = d.join(format!("run_{}.mzML", k + 1));
        std::fs::write(f, mzml(&ions(late), k as u64 + 1)).unwrap();
    }
    d
}

fn run(d: &Path, extra: &[&str]) -> Output {
    let mut a = vec!["features", "run_1.mzML", "run_2.mzML", "run_3.mzML"];
    a.extend_from_slice(extra);
    Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(a)
        .current_dir(d)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The data rows of the CSV whose m/z is within 0.01 of `mz`.
fn rows_at(csv: &str, mz: f64) -> usize {
    csv.lines()
        .skip(1)
        .filter(|l| {
            l.split(',')
                .nth(1)
                .and_then(|c| c.parse::<f64>().ok())
                .is_some_and(|m| (m - mz).abs() < 0.01)
        })
        .count()
}

#[test]
fn rt_ref_groups_the_late_runs_and_reports_the_shift_of_each_file() {
    let d = series_late("on", 0.8);
    let off = run(&d, &["--report", "off.json"]);
    assert_eq!(off.status.code(), Some(0), "{}", text(&off.stderr));
    let off_csv = text(&off.stdout);
    let on = run(&d, &["--rt-ref", "400.0@2.0:1", "--report", "on.json"]);
    assert_eq!(on.status.code(), Some(0), "{}", text(&on.stderr));
    let on_csv = text(&on.stdout);
    // without the reference a 0.8 min drift splits each ion in two rows; with it, one row each
    assert_eq!(rows_at(&off_csv, 250.1), 2, "{off_csv}");
    assert_eq!(rows_at(&on_csv, 250.1), 1, "{on_csv}");
    assert_eq!(rows_at(&on_csv, 455.3), 1, "{on_csv}");
    let err = text(&on.stderr);
    assert!(err.contains("rt reference run_2.mzML: +0.8 min"), "{err}");
    assert!(!text(&off.stderr).contains("rt reference"));
    let rep: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(d.join("on.json")).unwrap()).unwrap();
    assert!(
        rep["recipe"].as_str().unwrap().ends_with("rt_ref=400@2:1"),
        "{rep}"
    );
    let files = rep["files"].as_array().unwrap();
    let shifts: Vec<f64> = files
        .iter()
        .map(|f| f["rt_shift_min"].as_f64().unwrap())
        .collect();
    assert_eq!(shifts, vec![0.0, 0.8, 0.8], "{rep}");
    for f in files {
        assert_eq!(f["rt_ref"]["status"], "ok", "{f}");
        assert_eq!(f["rt_ref"]["ion_mz"], 400.0, "{f}");
    }
    let choices = rep["choices"].as_array().unwrap();
    assert!(choices.iter().any(|c| c["key"] == "rt_ref_tol"), "{rep}");
    assert_eq!(
        choices.iter().filter(|c| c["key"] == "rt_ref").count(),
        3,
        "{rep}"
    );
    // the report of a run without the flag has no member of it
    let plain = std::fs::read_to_string(d.join("off.json")).unwrap();
    assert!(
        !plain.contains("rt_ref") && !plain.contains("rt_shift_min"),
        "{plain}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn rt_ref_in_the_dry_run_and_a_bad_value() {
    let d = series("plan");
    let plan = run(&d, &["--rt-ref", "400@2", "--dry-run"]);
    assert_eq!(plan.status.code(), Some(0), "{}", text(&plan.stderr));
    let p: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let m = p["members"].as_array().unwrap();
    assert_eq!(m[1]["rt_shift_min"], 0.3, "{p}");
    assert_eq!(m[1]["rt_ref"]["span_min"], 0.6, "{p}");
    assert!(text(&plan.stderr).contains("rt reference run_3.mzML: +0.3 min"));
    for bad in ["400", "400@2:9", "x@2"] {
        let o = run(&d, &["--rt-ref", bad]);
        assert_eq!(o.status.code(), Some(2), "{bad}: {}", text(&o.stderr));
        assert!(o.stdout.is_empty());
    }
    let _ = std::fs::remove_dir_all(&d);
}
