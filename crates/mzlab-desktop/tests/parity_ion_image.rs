//! `/api/ionimage` (`ion_image`) gives the same text in the app (`rpc.rs` op `route`) and in the lazy `.wasm` `raw` (`tests/rotte_wasm_node.js`,
//! `MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`), on an invented raster with a hole: the total, an ion, its share, bad values; and the error
//! of a run without places.
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use mzlab_core::scantable::{place, PIXEL};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

const QUERIES: [&str; 7] = [
    "?k=0",
    "?mz=300.1&ppm=30",
    "?mz=450.2&tol=0.01&norm=tic&level=1",
    "?mz=700",
    "?mz=-1",
    "?norm=x",
    "?level=2",
];

/// Twelve scans on a raster of 4 x 4 pixels, every fourth one missing; two ions.
fn run(places: bool) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(12).unwrap();
    let cells = (0..16u8).filter(|c| c % 4 != c / 4).map(f64::from);
    for (i, c) in cells.enumerate() {
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.01 * i as f64,
            mz: vec![300.1, 450.2],
            intensity: vec![100.0 + 7.0 * i as f32, 3.0],
            ..Spectrum::default()
        };
        let extra = SpectrumExtra {
            params: match places {
                true => place(PIXEL, 5.0 + c % 4.0, 9.0 + (c / 4.0).floor()).to_vec(),
                false => Vec::new(),
            },
            ..SpectrumExtra::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn the_image_is_the_same_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let seen = same(&pkg, true);
    let map: Value = serde_json::from_str(seen[1]["s"].as_str().unwrap()).unwrap();
    assert_eq!(
        (map["schema"].as_str(), map["pixels"].as_i64()),
        (Some("ion-image/1"), Some(12))
    );
    let none = same(&pkg, false);
    assert!(
        none[1]["e"].as_str().unwrap().contains("err.image.none"),
        "{}",
        none[1]
    );
}

/// The answers of the module, each checked against the app.
fn same(pkg: &str, places: bool) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("image.mzML");
    std::fs::write(&file, run(places)).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    for op in ["lr_put", "lr_index"] {
        st.rpc(op, &json!({"name": "image.mzML", "fid": fid}), &[])
            .unwrap();
    }
    let mut plan = vec![json!({"op": "idxopen", "slot": 0, "name": "image.mzML"})];
    for q in QUERIES {
        plan.push(json!({"op": "route", "slot": 0, "path": "/api/ionimage", "query": q}));
    }
    let plan_file = dir.path().join("plan.json");
    std::fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    let idx = dir.path().join("idx").join("image.mzML.mzidx");
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .args([Path::new(pkg), &idx, &file, &plan_file])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    for (k, (step, w)) in plan.iter().zip(&wasm).enumerate() {
        let mut p = step.clone();
        p["fid"] = json!(fid);
        match st.rpc(step["op"].as_str().unwrap(), &p, &[]) {
            Ok(Answer::Text(t)) => {
                assert_eq!(w["s"].as_str(), Some(t.as_str()), "step {k}: {step}")
            }
            Ok(Answer::Bytes(_)) => panic!("bytes"),
            // the same key in both: the wasm's error is the JSON `{error_key, params}`
            Err(e) => assert!(
                w["e"]
                    .as_str()
                    .unwrap_or("")
                    .contains(&format!("\"{}\"", e.key)),
                "step {k}: {w}"
            ),
        }
    }
    wasm
}
