//! `/api/ionimage` (`ion_image`) gives the same text in the app (`rpc.rs` op `route`) and in the lazy `.wasm` `raw` (`tests/rotte_wasm_node.js`,
//! `MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`), on an invented raster with a hole: the total, an ion, its share, bad values; and the error
//! of a run without places. A run of transitions: the engine's `trace_places` and `trace_image` of `raw` against the app's one step.
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use mzlab_core::scantable::{place, PIXEL, SECTION, SIZE};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

const QUERIES: [&str; 9] = [
    "?k=0",
    "?mz=300.1&ppm=30",
    "?mz=450.2&tol=0.01&norm=tic&level=1",
    "?mz=700",
    "?mz=-1",
    "?norm=x",
    "?level=2",
    "?mz=300.1&norm=tic&z=2",
    "?z=7",
];

/// Twelve scans on a raster of 4 x 4 pixels, every fourth one missing; two ions.
fn run(places: bool) -> Vec<u8> {
    let head = Header {
        run_params: [
            (SIZE[0].into(), "50".into()),
            (SIZE[1].into(), "25.5".into()),
        ]
        .into(),
        ..Header::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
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
        let mut params = Vec::new();
        if places {
            params.extend(place(PIXEL, 5.0 + c % 4.0, 9.0 + (c / 4.0).floor()));
            // the last scan is of another section
            params.push((SECTION.into(), if i < 11 { "1" } else { "2" }.into()));
        }
        let extra = SpectrumExtra {
            params,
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
    let seen = same(&pkg, &run(true), &QUERIES);
    let map: Value = serde_json::from_str(seen[1]["s"].as_str().unwrap()).unwrap();
    assert_eq!(
        (map["schema"].as_str(), map["pixels"].as_i64()),
        (Some("ion-image/1"), Some(11))
    );
    assert_eq!((&map["pixel"]["y"], &map["z"]), (&json!(25.5), &json!(1)));
    let none = same(&pkg, &run(false), &QUERIES);
    assert!(
        none[1]["e"].as_str().unwrap().contains("err.image.none"),
        "{}",
        none[1]
    );
}

/// Two transitions of 4 points and the place of the stage at each.
fn transitions() -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let all = [
        (
            "SRM SIC Q1=300.1 Q3=100.2 function=1 offset=0 name=A",
            [1.0, 2.0, 3.0, 4.0],
        ),
        (
            "SRM SIC Q1=310.1 Q3=110.2 function=1 offset=1 name=B",
            [10.25, 20.0, 30.0, 40.0],
        ),
        ("Aim X Position function=1", [1.5, 1.55, 1.5, 1.55]),
        ("Aim Y Position function=1", [-0.5, -0.5, -0.4, -0.4]),
    ];
    w.open_chromatograms(all.len()).unwrap();
    for (index, (id, y)) in all.into_iter().enumerate() {
        let c = Chromatogram {
            index,
            id: id.into(),
            kind: if index < 2 {
                ChromKind::Srm
            } else {
                ChromKind::Analog
            },
            q1: None,
            q3: None,
            unit: "number of detector counts".into(),
            time: vec![0.1, 0.2, 0.3, 0.4],
            intensity: y.to_vec(),
        };
        w.chromatogram(&c).unwrap();
    }
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

#[test]
fn the_image_of_a_transition_is_the_same_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let queries = [
        "?tr=all",
        "?k=0&tr=1",
        "?tr=0&norm=tic",
        "?tr=2",
        "?tr=1&norm=x",
    ];
    let seen = same(&pkg, &transitions(), &queries);
    let map: Value = serde_json::from_str(seen[2]["s"].as_str().unwrap()).unwrap();
    assert_eq!(
        (map["transition"]["q3"].as_f64(), map["max"].as_f64()),
        (Some(110.2), Some(40.0))
    );
}

/// The answers of the module, each checked against the app.
fn same(pkg: &str, bytes: &[u8], queries: &[&str]) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("image.mzML");
    std::fs::write(&file, bytes).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    for op in ["lr_put", "lr_index"] {
        st.rpc(op, &json!({"name": "image.mzML", "fid": fid}), &[])
            .unwrap();
    }
    let mut plan = vec![json!({"op": "idxopen", "slot": 0, "name": "image.mzML"})];
    for q in queries {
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
