//! `spectrum get --deconvolve` in the app (`rpc.rs` op `specdeconv`), in the CLI and in the site: the app's rpc, `mzlab_core::specdeconv::deconvolve_text` (what the
//! lazy `.wasm` (`mzlab-specdeconv-wasm`) exports as `spec_deconv`) and the bytes of `mzlab-cli spectrum get --deconvolve` on a synthetic high-resolution mzML give the same `spec-deconv/1`
//! text and CSV, and the `.wasm` too when `MZLAB_DECONV_WASM_PKG` names its package (`tests/test_spec_deconv_wasm.py`). Masses and heights are invented.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_core::isogroup::{averagine_nominal, D_13C, ELECTRON_PROTON};
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// (neutral monoisotopic mass, charge, height of the tallest peak).
const IONS: [(f64, i32, f64); 3] = [
    (612.30870, 1, 6.0e5),
    (1488.72110, 2, 4.0e5),
    (2933.40260, 3, 2.5e5),
];

fn points() -> Vec<(f64, f64)> {
    let mut pts = vec![(355.06912, 1.5e4)];
    for (m, z, h) in IONS {
        let pat = averagine_nominal(m, 8);
        let top = pat.iter().copied().fold(0.0, f64::max);
        for (k, a) in pat.iter().enumerate() {
            if *a >= 0.02 * top {
                let mz = (m + k as f64 * D_13C) / z as f64 + ELECTRON_PROTON;
                pts.push(((mz * 1e5).round() / 1e5, (h * a / top).round()));
            }
        }
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts
}

/// Three identical high-resolution centroid MS1 scans at 1.0, 1.1 and 1.2 min (an FTMS filter: the analyzer makes the file high resolution).
fn mzml(pts: &[(f64, f64)]) -> Vec<u8> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(3).unwrap();
    for k in 0..3usize {
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: 1.0 + 0.1 * k as f64,
            polarity: 1,
            profile: false,
            filter: "FTMS + c ESI Full ms [150.00-2000.00]".into(),
            mz: pts.iter().map(|p| p.0).collect(),
            intensity: pts.iter().map(|p| p.1 as f32).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// The `.wasm` through Node, `{s}` or `{e}`.
fn wasm(dir: &Path, req: &str) -> Option<Value> {
    let pkg = std::env::var("MZLAB_DECONV_WASM_PKG").ok()?;
    let p = dir.join("request.json");
    std::fs::write(&p, req).unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/specdeconv_wasm_node.js"))
        .args([Path::new(&pkg), &p])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn deconvolution_matches_across_app_cli_and_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("hr.mzML");
    std::fs::write(&f, mzml(&points())).unwrap();
    let st = State::new();
    let fs = f.to_string_lossy().into_owned();
    for csv in [false, true] {
        let mut a: Vec<String> = [
            "spectrum",
            "get",
            &fs,
            "--scan",
            "2",
            "--deconvolve",
            "--set",
            "max_charge=4",
        ]
        .map(String::from)
        .to_vec();
        if csv {
            a.extend(["--format".into(), "csv".into()]);
        }
        let o = mzlab_cli::execute(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let cli = String::from_utf8(o.stdout).unwrap();
        // the request the CLI builds: the lines of `spectrum get` for that scan, the file's resolution and polarity, then --set
        let g = mzlab_cli::execute(&["spectrum", "get", &fs, "--scan", "2"].map(String::from));
        assert_eq!(g.code, 0, "{}", g.stderr);
        let pts: Value = serde_json::from_slice(&g.stdout).unwrap();
        let (mz, y): (Vec<f64>, Vec<f64>) = pts["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
            .unzip();
        let mut req = format!(
            "{{\"mz\":{},\"y\":{},\"mode\":\"hr\",\"polarity\":\"pos\"",
            json!(mz),
            json!(y)
        );
        req += if csv {
            ",\"format\":\"csv\",\"max_charge\":4}"
        } else {
            ",\"max_charge\":4}"
        };
        let want = mzlab_core::specdeconv::deconvolve_text(&req).unwrap();
        assert_eq!(
            cli.trim_end_matches('\n'),
            want.trim_end_matches('\n'),
            "csv {csv}"
        );
        assert_eq!(
            text(st.rpc("specdeconv", &json!({"request": req}), &[]).unwrap()),
            want
        );
        if let Some(w) = wasm(dir.path(), &req) {
            assert_eq!(w["s"].as_str(), Some(want.as_str()), "{w}");
        }
        if !csv {
            let v: Value = serde_json::from_str(&want).unwrap();
            let z: Vec<i64> = v["clusters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["charge"].as_i64().unwrap())
                .collect();
            assert_eq!(z, vec![1, 2, 3], "{v}");
            for ((m, _, _), c) in IONS.iter().zip(v["clusters"].as_array().unwrap()) {
                let got = c["neutral_mass"].as_f64().unwrap();
                assert!(((got - m) / m * 1e6).abs() < 2.0, "{got} against {m}");
            }
        }
    }
}

#[test]
fn a_refused_request_has_the_same_error_key_everywhere() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    for (req, key) in [
        (
            "{\"mz\":[300.1],\"y\":[5],\"mode\":\"unit\"}",
            "err.deconv.unit",
        ),
        ("{\"mz\":[300.1],\"y\":[5],\"nope\":1}", "err.deconv.param"),
        (
            "{\"mz\":[300.1],\"y\":[5],\"tol_ppm\":0}",
            "err.deconv.value",
        ),
    ] {
        assert_eq!(
            mzlab_core::specdeconv::deconvolve_text(req)
                .unwrap_err()
                .key,
            key
        );
        let app = st.rpc("specdeconv", &json!({"request": req}), &[]);
        assert!(app.err().unwrap().to_string().contains(key), "{req}");
        if let Some(w) = wasm(dir.path(), req) {
            assert!(w["e"].as_str().unwrap().contains(key), "{w}");
        }
    }
}
