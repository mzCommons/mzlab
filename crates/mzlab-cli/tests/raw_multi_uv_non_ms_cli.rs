//! End-to-end CLI tests for multi-UV (`UV_VIS_1`, `UV_VIS_2`), multi-pressure (`Pump_A`, `Pump_B`),
//! and 0-MS UV-only Thermo `.raw` files across `file channels`, `file items`, `trace chrom`, and `file convert` (`#4932`).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

#[path = "shared/cli_at.rs"]
mod cli_at;

use cli_at::cli;
use std::process::Output;

#[path = "../../mzlab-lettori/tests/common_thermo_multi_uv/mod.rs"]
mod raw_fixture;
use raw_fixture::{build_raw, AnalogSpec};

fn json(o: &Output) -> serde_json::Value {
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&o.stdout)))
}

fn multi_uv_pressure_raw() -> Vec<u8> {
    build_raw(
        3,
        &[
            AnalogSpec {
                name: "UV_VIS_1",
                unit: "mAU",
                stride_16: true,
                points: &[(0.1, 10.0), (0.5, 42.0), (1.0, 15.0)],
            },
            AnalogSpec {
                name: "UV_VIS_2",
                unit: "mAU",
                stride_16: true,
                points: &[(0.2, 5.0), (0.6, 88.0), (1.1, 12.0)],
            },
            AnalogSpec {
                name: "Pump_A",
                unit: "bar",
                stride_16: false,
                points: &[(0.0, 210.0), (0.6, 225.0), (1.2, 215.0)],
            },
            AnalogSpec {
                name: "Pump_B",
                unit: "psi",
                stride_16: false,
                points: &[(0.0, 1450.377), (0.6, 2900.754), (1.2, 1450.377)],
            },
        ],
        false,
    )
}

fn uv_only_raw() -> Vec<u8> {
    build_raw(
        0,
        &[
            AnalogSpec {
                name: "UV_VIS_1",
                unit: "mAU",
                stride_16: true,
                points: &[(0.5, 11.0), (2.0, 55.0), (4.5, 13.0)],
            },
            AnalogSpec {
                name: "UV_VIS_2",
                unit: "mAU",
                stride_16: true,
                points: &[(0.5, 21.0), (2.5, 99.0), (4.5, 24.0)],
            },
        ],
        false,
    )
}

#[test]
fn cli_exposes_multi_uv_and_multi_pressure_channels() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::write(d.join("multi.raw"), multi_uv_pressure_raw()).unwrap();

    let ch_multi = json(&cli(&["file", "channels", "multi.raw", "--json"], d));
    let chans = ch_multi["channels"].as_array().unwrap();
    assert!(!chans.iter().any(|c| c["id"] == "uv:twc"));
    assert!(chans.iter().any(|c| c["id"] == "an:1"
        && c["family"] == "uv"
        && c["code"] == "UV"
        && c["has_spectra"] == false
        && c["label"].as_str().unwrap().contains("UV_VIS_1")));
    let uv2 = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("UV_VIS_2")))
        .unwrap();
    assert_eq!(uv2["family"], "uv");
    assert_eq!(uv2["code"], "UV");
    let pump_a = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("Pump_A")))
        .unwrap();
    let pump_b = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("Pump_B")))
        .unwrap();
    assert_eq!(pump_a["family"], "an");
    assert_eq!(pump_b["family"], "an");

    let items_multi = json(&cli(
        &["file", "items", "multi.raw", "--no-points", "--json"],
        d,
    ));
    let analog = items_multi["items"][0]["info"]["analog"]
        .as_array()
        .unwrap();
    assert!(analog
        .iter()
        .any(|a| a["id"] == "UV_VIS_2" && a["kind"] == "pda"));
    assert!(analog
        .iter()
        .any(|a| a["id"] == "Pump_A" && a["kind"] == "pressure"));
    assert!(analog
        .iter()
        .any(|a| a["id"] == "Pump_B" && a["kind"] == "pressure"));

    let tr_uv2 = json(&cli(
        &[
            "trace",
            "chrom",
            "multi.raw",
            "--id",
            uv2["id"].as_str().unwrap(),
            "--json",
        ],
        d,
    ));
    assert_eq!(tr_uv2["schema"], "trace/1");
    assert_eq!(tr_uv2["y_unit"], "mAU");
    assert_eq!(tr_uv2["n_points"], 3);
    assert_eq!(tr_uv2["points"][1][1].as_f64().unwrap(), 88.0);

    let tr_pb = json(&cli(
        &[
            "trace",
            "chrom",
            "multi.raw",
            "--id",
            pump_b["id"].as_str().unwrap(),
            "--json",
        ],
        d,
    ));
    assert_eq!(tr_pb["schema"], "trace/1");
    assert_eq!(tr_pb["y_unit"], "bar");
    assert!((tr_pb["points"][1][1].as_f64().unwrap() - 200.0).abs() < 0.05);
}

#[test]
fn cli_exposes_and_converts_uv_only_zero_ms_raw() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::write(d.join("uv_only.raw"), uv_only_raw()).unwrap();

    let ch_uv = json(&cli(&["file", "channels", "uv_only.raw", "--json"], d));
    assert_eq!(ch_uv["kind"]["proposed"], "uv-only");
    assert_eq!(ch_uv["kind"]["reason"], "uv_only");
    let uv_chans = ch_uv["channels"].as_array().unwrap();
    assert!(!uv_chans.iter().any(|c| c["id"] == "tic"));
    assert!(!uv_chans.iter().any(|c| c["id"] == "uv:twc"));
    assert!(uv_chans
        .iter()
        .any(|c| c["id"] == "an:0" && c["family"] == "uv" && c["has_spectra"] == false));
    assert!(uv_chans.iter().any(|c| c["family"] == "uv"
        && c["code"] == "UV"
        && c["id"].as_str().is_some_and(|id| id.starts_with("an:"))));

    let items_uv = json(&cli(
        &["file", "items", "uv_only.raw", "--no-points", "--json"],
        d,
    ));
    assert_eq!(items_uv["items"][0]["info"]["kind"], "pda");
    assert_eq!(items_uv["items"][0]["info"]["rt_min"], 0.5);
    assert_eq!(items_uv["items"][0]["info"]["rt_max"], 4.5);

    let out_dir = d.join("mzml_out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let _conv = json(&cli(
        &[
            "file",
            "convert",
            "uv_only.raw",
            "--workers",
            "1",
            "--out",
            out_dir.to_str().unwrap(),
            "--json",
        ],
        d,
    ));
    let mzml_path = out_dir.join("uv_only.mzML");
    let val = json(&cli(
        &["file", "validate", mzml_path.to_str().unwrap(), "--json"],
        d,
    ));
    assert_eq!(val["files"][0]["valid"], true, "{val}");
    assert_eq!(val["files"][0]["spectra"], 0, "{val}");
    assert_eq!(val["files"][0]["chromatograms"], 2, "{val}");
}
