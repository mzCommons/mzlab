//! A spectrum minus the mean of TWO background windows (`bgrt2`, `bgrt3`; `spectrum get --minus-rt A,B,C,D`), with the `bg` evidence (`bgev=1`):
//! the app, the site's engine, the CLI and the engine `.wasm` (`MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`) give the same text.
//! Synthetic centroid file, numbers invented: a background ion that steps from 900 (before the peak) to 1000 (under it) to 1100 (after it), a peak ion
//! of 200 that rises to 5000 under the peak, and an ion of 50 present only outside the peak (clipped below zero).
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_core::idxread::Index;
use mzlab_core::routes::{Query, Routes};
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

const PEAK: (f64, f64) = (4.975, 5.225);
const BEFORE: (f64, f64) = (4.575, 4.825);
const AFTER: (f64, f64) = (5.375, 5.625);

/// 201 centroid MS1 scans every 0.05 min from 0 to 10 min.
fn steps_mzml() -> Vec<u8> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(201).unwrap();
    for k in 0..201usize {
        let rt = k as f64 * 0.05;
        let under = rt > 4.9 && rt < 5.3;
        let bg = if rt < 4.9 {
            900.0
        } else if under {
            1000.0
        } else {
            1100.0
        };
        let (mut mz, mut intensity) = (
            vec![150.1, 233.2],
            vec![bg, if under { 5000.0 } else { 200.0 }],
        );
        if !under {
            mz.push(301.3);
            intensity.push(50.0);
        }
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            mz,
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn query(two: bool) -> String {
    let mut q = format!(
        "?k=0&rt0={}&rt1={}&level=1&bgk=0&bgrt0={}&bgrt1={}&bgev=1",
        PEAK.0, PEAK.1, BEFORE.0, BEFORE.1
    );
    if two {
        q += &format!("&bgrt2={}&bgrt3={}", AFTER.0, AFTER.1);
    }
    q
}

/// The engine's answer for a background query on the file itself.
fn diff<R: mzlab_core::idxread::ReadAt>(r: &mut Routes<R>, q: &str) -> String {
    let req = r.diff_request(&Query::parse(q)).unwrap().unwrap();
    mzlab_core::specdiff::spectrum_diff(r, None, &req)
        .unwrap()
        .unwrap()
}

#[test]
fn two_background_windows_match_across_site_app_cli_and_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("steps.mzML");
    std::fs::write(&file, steps_mzml()).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": "steps.mzML", "fid": fid}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "steps.mzML"}), &[])
        .unwrap();
    st.rpc("idxopen", &json!({"slot": 0, "name": "steps.mzML"}), &[])
        .unwrap();
    let idx_path = dir.path().join("idx").join("steps.mzML.mzidx");
    let bytes = std::fs::read(&idx_path).unwrap();
    let len = bytes.len() as u64;
    let mut site = Routes::new(Index::open(bytes, len).unwrap());
    let mut cli = Routes::new(Index::open(std::fs::File::open(&idx_path).unwrap(), len).unwrap());
    let mut answers = vec![];
    for two in [false, true] {
        let q = query(two);
        let app = text(
            st.rpc(
                "specbg",
                &json!({"slot": 0, "path": "/api/spectrum", "query": q}),
                &[],
            )
            .unwrap(),
        );
        assert_eq!(diff(&mut site, &q), app, "{q}");
        assert_eq!(diff(&mut cli, &q), app, "{q}");
        answers.push(app);
    }
    let one: Value = serde_json::from_str(&answers[0]).unwrap();
    let two: Value = serde_json::from_str(&answers[1]).unwrap();
    // one window before the peak leaves 100 of the stepping background; the two windows take it away and the peak ion keeps 5000 - 200
    assert_eq!(lines(&one), vec![(150.1, 100.0), (233.2, 4800.0)]);
    assert_eq!(lines(&two), vec![(233.2, 4800.0)]);
    let bg = &two["bg"];
    assert_eq!(
        bg["windows"],
        json!([[BEFORE.0, BEFORE.1], [AFTER.0, AFTER.1]])
    );
    assert_eq!(bg["scans"], json!([5, 5]));
    assert_eq!(
        (bg["clipped"].as_i64(), bg["clipped_sum"].as_f64()),
        (Some(1), Some(-50.0))
    );
    assert_eq!(
        (bg["match"].as_str(), bg["factor"].as_f64()),
        (Some("nominal"), Some(1.0))
    );
    assert_eq!(one["bg"]["scans"], json!([5]));
    cli_matches(&file, &two);
    wasm_matches(dir.path(), &idx_path, &file, &answers);
}

/// The `mz`/`y` pairs of a spectrum answer.
fn lines(v: &Value) -> Vec<(f64, f64)> {
    v["mz"]
        .as_array()
        .unwrap()
        .iter()
        .zip(v["y"].as_array().unwrap())
        .map(|(m, y)| (m.as_f64().unwrap(), y.as_f64().unwrap()))
        .collect()
}

/// The CLI: the same lines and the engine's `bg` member in `evidence.minus`.
fn cli_matches(file: &Path, two: &Value) {
    let f = file.to_string_lossy().into_owned();
    let w = format!("{},{},{},{}", BEFORE.0, BEFORE.1, AFTER.0, AFTER.1);
    let args: Vec<String> = [
        "spectrum",
        "get",
        &f,
        "--rt",
        &format!("{},{}", PEAK.0, PEAK.1),
        "--minus-rt",
        &w,
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    let o = mzlab_cli::execute(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let got: Value = serde_json::from_slice(&o.stdout).unwrap();
    let pts: Vec<(f64, f64)> = got["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
        .collect();
    assert_eq!(pts, lines(two), "{got}");
    assert_eq!(got["evidence"]["minus"]["bg"], two["bg"]);
}

/// The engine `.wasm` gives the same text when `MZLAB_WASM_PKG` points at its package.
fn wasm_matches(dir: &Path, idx: &Path, file: &Path, answers: &[String]) {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let mut plan = vec![json!({"op": "idxopen", "slot": 0, "name": "steps.mzML"})];
    plan.extend(
        [false, true].iter().map(
            |&t| json!({"op": "specbg", "slot": 0, "path": "/api/spectrum", "query": query(t)}),
        ),
    );
    let plan_file = dir.join("plan_bg_two.json");
    std::fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .args([Path::new(&pkg), idx, file, &plan_file])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    for (k, a) in answers.iter().enumerate() {
        assert_eq!(
            wasm[k + 1]["s"].as_str(),
            Some(a.as_str()),
            "{}",
            query(k == 1)
        );
    }
}
