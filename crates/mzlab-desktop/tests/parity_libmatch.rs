//! The library match in the app (`rpc.rs` op `libmatch`), in the CLI (`spectrum match`) and in the site (`MatchSet.matchText` of the library `.wasm`): the same request over the same two
//! `.mzlib` files gives the same `libmatch/1` text everywhere. The `.wasm` leg runs when `MZLAB_LIBMATCH_WASM_PKG` names its package (`tests/test_libmatch_wasm.py`).
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

const MZ: [f64; 6] = [61.1, 82.2, 103.3, 124.4, 155.5, 176.6];
const IT: [f64; 6] = [100.0, 400.0, 900.0, 300.0, 700.0, 200.0];

/// A library of one spectrum; the numbers are invented.
fn library(path: &Path, name: &str, key: &str, scale: f64) {
    let s = Spectrum {
        prec: 211.2,
        pol: 1,
        mz: MZ.to_vec(),
        it: IT.iter().map(|v| v * scale + 10.0).collect(),
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            accession: format!("ACC-{name}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    };
    std::fs::write(path, build_in_memory(&[s], BuildOpts::default()).unwrap().0).unwrap();
}

fn wasm(request: &Path, libs: &[PathBuf]) -> Option<serde_json::Value> {
    let pkg = std::env::var("MZLAB_LIBMATCH_WASM_PKG").ok()?;
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/libmatch_wasm_node.js"))
        .arg(&pkg)
        .arg(request)
        .args(libs)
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
fn library_match_is_the_same_in_the_app_the_cli_and_the_wasm() {
    let v = same_everywhere(&json!({}));
    assert!(v.get("isotopes").is_none());
}

/// A scan that isolated M+1: the isotope peaks are joined on every route, and the scores as measured are given.
#[test]
fn a_window_on_an_isotope_peak_is_the_same_in_the_app_the_cli_and_the_wasm() {
    let v = same_everywhere(
        &json!({"acquisition": "DDA", "window_lo": 211.7, "window_hi": 212.7, "charge": 1}),
    );
    assert_eq!(v["isotopes"]["isolated"], 1);
    assert_eq!(v["isotopes"]["monoisotopic"], false);
    assert!(v["compounds"][0]["spectra"][0]["measured"]["entropy"].is_number());
    assert!(v.get("coisolation").is_none());
    linked_surveys();
}

fn linked_surveys() {
    let mut q = json!({
        "acquisition":"DDA", "window_lo":211.0, "window_hi":212.7, "charge":1,
        "source_id":"sample", "scan_id":"fragment",
        "coisolation":{
            "schema":"libmatch-coisolation/1", "provenance":"synthetic resolved survey",
            "source_id":"sample", "scan_id":"fragment", "survey_scan_id":"survey",
            "target_id":"selected", "polarity":1, "window_lo":211.0, "window_hi":212.7,
            "coverage":{"complete":true, "lo":211.0, "hi":212.7},
            "precursors":[{"id":"selected","mz":211.2,"independent":true,"polarity":1}]
        }
    });
    assert_eq!(same_everywhere(&q)["coisolation"]["status"], "clean");
    q["coisolation"]["precursors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"other","mz":211.5,"independent":true,"polarity":1}));
    assert_eq!(same_everywhere(&q)["coisolation"]["status"], "mixed");
    q["scan_id"] = json!("another");
    assert_eq!(
        same_everywhere(&q)["coisolation"]["reason"],
        "scan_mismatch"
    );
    q["scan_id"] = json!("fragment");
    q["window_lo"] = json!(211.7);
    q["coisolation"]["window_lo"] = json!(211.7);
    assert_eq!(
        same_everywhere(&q)["coisolation"]["reason"],
        "target_outside_window"
    );
}

/// One request, with the members of `window` added, through the app, the CLI and the `.wasm`.
fn same_everywhere(window: &serde_json::Value) -> serde_json::Value {
    let with = |mut v: serde_json::Value| {
        let extra = window.as_object().unwrap().clone();
        v.as_object_mut().unwrap().extend(extra);
        v.to_string()
    };
    let dir = tempfile::tempdir().unwrap();
    let libs = [dir.path().join("one.mzlib"), dir.path().join("two.mzlib")];
    library(&libs[0], "one", "AAAAAAAAAAAAAA-AAAAAAAAAA-N", 1.0);
    library(&libs[1], "two", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", 0.5);
    let request = with(
        json!({"prec": 211.2, "pol": 1, "mz": MZ, "it": IT, "tol": 10, "tol_unit": "ppm",
        "frag_da": 0.01, "top": 15, "names": ["one", "two"]}),
    );
    let file = dir.path().join("request.json");
    std::fs::write(&file, &request).unwrap();

    let want = mzlab_lib::libmatch_req::match_files(&libs, &request).unwrap();
    let st = State::new();
    let app = match st
        .rpc("libmatch", &json!({"paths": libs, "request": request}), &[])
        .unwrap()
    {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    assert_eq!(app, want);

    let doc = dir.path().join("spec.json");
    std::fs::write(
        &doc,
        with(json!({"mz": MZ, "it": IT, "prec": 211.2, "polarity": 1})),
    )
    .unwrap();
    let mut a: Vec<String> = ["spectrum", "match", "--spectrum"]
        .iter()
        .map(|x| x.to_string())
        .collect();
    a.push(doc.to_string_lossy().into_owned());
    for l in &libs {
        a.extend(["--lib".to_string(), l.to_string_lossy().into_owned()]);
    }
    let o = mzlab_cli::execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    // the CLI names the libraries by file stem (the request above names them the same) and writes the same text
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));

    if let Some(w) = wasm(&file, &libs) {
        assert_eq!(w["s"].as_str(), Some(want.as_str()), "{w}");
    }
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    // the same compound in both libraries: one compound, two spectra, the better first
    assert_eq!(v["compounds"].as_array().unwrap().len(), 1);
    assert_eq!(v["compounds"][0]["spectra"].as_array().unwrap().len(), 2);
    v
}

/// The EI match (`"ei": true`, no precursor) takes the same three routes: the app op, `spectrum match --set ei=true` and the library `.wasm`.
#[test]
fn ei_match_is_the_same_in_the_app_the_cli_and_the_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("gc.mzlib");
    let mk = |name: &str, key: &str, ri: f64, scale: f64| Spectrum {
        prec: 0.0,
        pol: 1,
        mz: MZ.to_vec(),
        it: IT.iter().map(|v| v * scale + 10.0).collect(),
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            accession: format!("ACC-{name}"),
            ..Meta::default()
        },
        rt: None,
        ri: Some(ri),
        ei: true,
        isolation: None,
    };
    let spectra = [
        mk("alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N", 1000.0, 1.0),
        mk("beta", "BBBBBBBBBBBBBB-AAAAAAAAAA-N", 1030.0, 0.5),
    ];
    std::fs::write(
        &lib,
        build_in_memory(&spectra, BuildOpts::default()).unwrap().0,
    )
    .unwrap();
    let libs = [lib];
    let request = json!({"ei": true, "mz": MZ, "it": IT, "ri": 1002, "ri_window": 20, "top": 15, "names": ["gc"]}).to_string();
    let file = dir.path().join("request.json");
    std::fs::write(&file, &request).unwrap();
    let want = mzlab_lib::libmatch_req::match_files(&libs, &request).unwrap();
    let st = State::new();
    let app = match st
        .rpc("libmatch", &json!({"paths": libs, "request": request}), &[])
        .unwrap()
    {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    assert_eq!(app, want);

    let doc = dir.path().join("spec.json");
    std::fs::write(&doc, json!({"mz": MZ, "it": IT}).to_string()).unwrap();
    let a = vec![
        "spectrum".to_string(),
        "match".into(),
        "--spectrum".into(),
        doc.to_string_lossy().into_owned(),
        "--lib".into(),
        libs[0].to_string_lossy().into_owned(),
        "--set".into(),
        "ei=true,ri=1002,ri_window=20".into(),
    ];
    let o = mzlab_cli::execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    if let Some(w) = wasm(&file, &libs) {
        assert_eq!(w["s"].as_str(), Some(want.as_str()), "{w}");
    }
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    assert_eq!(
        v["compounds"].as_array().unwrap().len(),
        1,
        "beta is 28 index units away: outside the window"
    );
    assert_eq!(v["compounds"][0]["name"], "alpha");
    assert_eq!(
        v["compounds"][0]["spectra"][0]["score_kind"],
        "stein_cosine"
    );
}

/// The warning flags (`flags: true` with a survey scan and a blank) take the same three routes: the app op, `spectrum match --set flags=true` on a spectrum document and the library `.wasm`.
#[test]
fn flags_are_the_same_in_the_app_the_cli_and_the_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let libs = [dir.path().join("one.mzlib")];
    library(&libs[0], "one", "AAAAAAAAAAAAAA-AAAAAAAAAA-N", 1.0);
    let ms1 = json!({"mz": [211.2, 229.210565], "it": [1000.0, 400.0]});
    let blank = json!({"mz": [211.2], "it": [50.0]});
    let request = json!({"prec": 211.2, "pol": 1, "mz": MZ, "it": IT, "tol": 10, "tol_unit": "ppm",
        "frag_da": 0.01, "top": 15, "names": ["one"], "flags": true, "ms1": ms1, "blank": blank})
    .to_string();
    let file = dir.path().join("request.json");
    std::fs::write(&file, &request).unwrap();
    let want = mzlab_lib::libmatch_req::match_files(&libs, &request).unwrap();
    let st = State::new();
    let app = match st
        .rpc("libmatch", &json!({"paths": libs, "request": request}), &[])
        .unwrap()
    {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    assert_eq!(app, want);
    let doc = dir.path().join("spec.json");
    std::fs::write(
        &doc,
        json!({"mz": MZ, "it": IT, "prec": 211.2, "polarity": 1, "ms1": ms1, "blank": blank})
            .to_string(),
    )
    .unwrap();
    let a: Vec<String> = [
        "spectrum",
        "match",
        "--spectrum",
        &doc.to_string_lossy(),
        "--lib",
        &libs[0].to_string_lossy(),
        "--set",
        "tol=10,tol_unit=ppm,flags=true",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    let o = mzlab_cli::execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    if let Some(w) = wasm(&file, &libs) {
        assert_eq!(w["s"].as_str(), Some(want.as_str()), "{w}");
    }
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    assert_eq!(
        v["flags"]["checked"],
        json!(["lead", "in_source", "adduct", "blank"])
    );
}

/// Measured numbers have up to 17 digits: every route reads them to the last bit (`serde_json` needs `float_roundtrip` for it, and the `.wasm` was built without).
#[test]
fn numbers_of_seventeen_digits_are_read_the_same_everywhere() {
    let dir = tempfile::tempdir().unwrap();
    let libs = [dir.path().join("one.mzlib")];
    library(&libs[0], "one", "AAAAAAAAAAAAAA-AAAAAAAAAA-N", 1.0);
    let mz: Vec<f64> = MZ
        .into_iter()
        .chain((1..150).map(|i| 60.0 + f64::from(i) * 145.0 / 151.0))
        .collect();
    let it: Vec<f64> = mz.iter().map(|m| 700.0 / m.sqrt()).collect();
    let request = json!({"prec": 211.2, "pol": 1, "mz": mz, "it": it, "tol": 10, "tol_unit": "ppm",
        "frag_da": 0.01, "top": 15, "names": ["one"]})
    .to_string();
    let file = dir.path().join("request.json");
    std::fs::write(&file, &request).unwrap();
    let want = mzlab_lib::libmatch_req::match_files(&libs, &request).unwrap();
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    assert_eq!(v["compounds"].as_array().unwrap().len(), 1);
    if let Some(w) = wasm(&file, &libs) {
        assert_eq!(w["s"].as_str(), Some(want.as_str()), "{w}");
    }
}
