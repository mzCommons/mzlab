//! `spectrum residual` in the app (`rpc.rs` op `specresidual`), in the CLI and in the site: the page asks the engine for the `rebin=nominal` spectrum of each side and
//! hands the two answers to the function; the app's rpc, `mzlab_lib::specresid` (what the library `.wasm` exports) and the bytes of `mzlab-cli spectrum residual` give
//! the same text on three synthetic cases, and the `.wasm` too when `MZLAB_SPECRESID_WASM_PKG` names its package (`tests/test_spectrum_residual_wasm.py`).
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::State;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One side: precursor and centroids at whole masses (numbers invented).
type Side = (f64, Vec<(f64, f32)>);

/// A product-ion mzML of one scan at 1 min, collision energy 30.
fn mzml(prec: f64, peaks: &[(f64, f32)]) -> Vec<u8> {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(1).unwrap();
    let s = mzlab_core::mzml::Spectrum {
        index: 0,
        id: "scan=1".into(),
        level: 2,
        rt: 1.0,
        polarity: 1,
        filter: format!("ITMS + c ESI d Full ms2 {prec}@cid30 [50.00-400.00]"),
        precursor: Some(prec),
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1).collect(),
        ..Default::default()
    };
    let extra = SpectrumExtra {
        ce: Some(30.0),
        ..Default::default()
    };
    w.spectrum_with(&s, &extra).unwrap();
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

struct Setup {
    dir: tempfile::TempDir,
    files: [PathBuf; 2],
    precs: [f64; 2],
    st: State,
}

fn setup(sides: [Side; 2]) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let mut files = [PathBuf::new(), PathBuf::new()];
    for (k, (prec, peaks)) in sides.iter().enumerate() {
        let name = ["a.mzML", "b.mzML"][k];
        files[k] = dir.path().join(name);
        std::fs::write(&files[k], mzml(*prec, peaks)).unwrap();
        let (fid, _) = st.pick(files[k].clone()).unwrap();
        st.rpc("lr_put", &json!({"name": name, "fid": fid}), &[])
            .unwrap();
        st.rpc("lr_index", &json!({"name": name}), &[]).unwrap();
        st.rpc("idxopen", &json!({"slot": k, "name": name}), &[])
            .unwrap();
    }
    let precs = [sides[0].0, sides[1].0];
    Setup {
        dir,
        files,
        precs,
        st,
    }
}

/// The request the page builds: each side's name, route query, precursor, collision energies and the route's own answer.
fn sides(s: &Setup) -> String {
    let mut out = Vec::new();
    for k in 0..2 {
        let (name, prec) = (["a.mzML", "b.mzML"][k], s.precs[k]);
        let query = format!("rt0=1&rt1=1&level=2&precursor={prec}&rebin=nominal");
        let answer = text(
            s.st.rpc(
                "route",
                &json!({"slot": k, "path": "/api/spectrum", "query": query}),
                &[],
            )
            .unwrap(),
        );
        out.push(format!(
            "{{\"name\":\"{name}\",\"query\":\"{query}\",\"precursor\":{prec},\"ce_values\":[30],\"spectrum\":{answer}}}"
        ));
    }
    format!("{{\"a\":{},\"b\":{}}}", out[0], out[1])
}

/// The CLI command's own bytes for the same two selections.
fn cli(s: &Setup, set: Option<&str>) -> String {
    let mut a: Vec<String> = vec!["spectrum".into(), "residual".into()];
    a.extend(s.files.iter().map(|f| f.to_string_lossy().into_owned()));
    for (k, side) in ["a", "b"].iter().enumerate() {
        a.extend([
            format!("--{side}-rt"),
            "1".into(),
            format!("--{side}-precursor"),
            s.precs[k].to_string(),
        ]);
    }
    if let Some(x) = set {
        a.extend(["--set".to_string(), x.to_string()]);
    }
    let o = mzlab_cli::execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

/// The `.wasm` through Node, `{s}` or `{e}`.
fn wasm(s: &Setup, params: &str, sides: &str) -> Option<serde_json::Value> {
    let pkg = std::env::var("MZLAB_SPECRESID_WASM_PKG").ok()?;
    let (p, q) = (
        s.dir.path().join("params.json"),
        s.dir.path().join("sides.json"),
    );
    std::fs::write(&p, params).unwrap();
    std::fs::write(&q, sides).unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/specresid_wasm_node.js"))
        .args([Path::new(&pkg), &p, &q])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

/// The three cases: a 1:1 mix with one shared fragment, a product (+16) against its parent, a pure spectrum (three times the reference).
fn cases() -> Vec<[Side; 2]> {
    vec![
        [
            (200.1, vec![(80.0, 50.0), (95.0, 60.0), (120.0, 300.0)]),
            (200.1, vec![(80.0, 50.0), (120.0, 100.0)]),
        ],
        [
            (316.0, vec![(150.0, 100.0), (216.0, 40.0)]),
            (300.0, vec![(150.0, 100.0), (200.0, 40.0)]),
        ],
        [
            (200.1, vec![(80.0, 30.0), (120.0, 60.0)]),
            (200.1, vec![(80.0, 10.0), (120.0, 20.0)]),
        ],
    ]
}

#[test]
fn spectrum_residual_matches_across_app_cli_and_wasm() {
    for (case, sd) in cases().into_iter().enumerate() {
        let s = setup(sd);
        let sides = sides(&s);
        for (params, set) in [
            ("{}", None),
            (
                "{\"shared_ratio\":1.5,\"scale\":1}",
                Some("shared_ratio=1.5,scale=1"),
            ),
        ] {
            let want = mzlab_lib::specresid::residual_text(params, &sides).unwrap();
            let app = text(
                s.st.rpc(
                    "specresidual",
                    &json!({"params": params, "sides": sides}),
                    &[],
                )
                .unwrap(),
            );
            assert_eq!(app, want, "case {case} {params}");
            assert_eq!(cli(&s, set), format!("{want}\n"), "case {case} {params}");
            if let Some(w) = wasm(&s, params, &sides) {
                assert_eq!(w["s"].as_str(), Some(want.as_str()), "{params}: {w}");
            }
        }
        let v: serde_json::Value =
            serde_json::from_str(&mzlab_lib::specresid::residual_text("{}", &sides).unwrap())
                .unwrap();
        let n = v["counts"]["left"].as_f64().unwrap() + v["counts"]["shared"].as_f64().unwrap();
        assert_eq!(n, [2.0, 0.0, 0.0][case], "case {case}: {v}");
    }
}

#[test]
fn a_refused_request_has_the_same_error_key_everywhere() {
    let s = setup(cases().remove(0));
    let sides = sides(&s);
    for (params, key) in [
        ("{\"nope\":1}", "err.spectrum.residual.param"),
        ("{\"shared_ratio\":0.5}", "err.spectrum.residual.value"),
    ] {
        let e = mzlab_lib::specresid::residual_json(params, &sides).unwrap_err();
        let app = s.st.rpc(
            "specresidual",
            &json!({"params": params, "sides": sides}),
            &[],
        );
        assert!(e.contains(key), "{e}");
        assert!(app.err().unwrap().to_string().contains(key), "{params}");
        if let Some(w) = wasm(&s, params, &sides) {
            assert!(w["e"].as_str().unwrap().contains(key), "{w}");
        }
    }
}
