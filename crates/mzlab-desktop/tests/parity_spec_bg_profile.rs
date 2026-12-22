//! A spectrum minus the background on a high-resolution PROFILE level, from the file itself and from another file. The level is held in single
//! precision, so the spacing of its points comes from the mzML: `specbg` answers nothing until both files were read, the page then asks the `steps` of
//! each (`rust-scans.js`) and `specbg` again. The app, the CLI and the engine `.wasm` (`MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`) give
//! the same lines. Invented numbers: a flat ion at 400.2 in both files, an ion at 250.1 only in the main one, from 3 min on.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn bell(x: f64) -> f64 {
    (-(x / 0.01).powi(2)).exp()
}

/// 100 Orbitrap profile survey scans 0.05 min apart, points every 0.004 around m/z 250 and 400.
fn profile_mzml(ion: f64) -> Vec<u8> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(100).unwrap();
    let mz: Vec<f64> = [250.0, 400.0]
        .iter()
        .flat_map(|a| (0..100).map(move |i| a + f64::from(i) * 0.004))
        .collect();
    for k in 0..100 {
        let rt = 0.05 * k as f64;
        let rise = if rt > 3.0 { ion } else { 0.0 };
        let intensity = mz
            .iter()
            .map(|&m| (rise * bell(m - 250.1) + 500.0 * bell(m - 400.2)) as f32)
            .collect();
        w.spectrum(&Spectrum {
            index: k,
            id: format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: true,
            filter: "FTMS + p ESI Full ms [100.0000-1000.0000]".into(),
            mz: mz.clone(),
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn query(bgk: u32) -> String {
    format!("?k=0&rt0=3.5&rt1=4.5&level=1&bgk={bgk}&bgrt0=1&bgrt1=2&bgev=1")
}

fn text(st: &State, op: &str, p: Value) -> String {
    match st.rpc(op, &p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

/// The app with `names` put, indexed and open in the slots 0, 1, ..; returns it with the ids of the files.
fn app(dir: &Path, names: &[&str]) -> (State, Vec<u32>) {
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    let mut fids = vec![];
    for (slot, name) in names.iter().enumerate() {
        let (fid, _) = st.pick(dir.join(name)).unwrap();
        text(&st, "lr_put", json!({"name": name, "fid": fid}));
        text(&st, "lr_index", json!({"name": name}));
        text(&st, "idxopen", json!({"slot": slot, "name": name}));
        fids.push(fid);
    }
    (st, fids)
}

/// `(m/z, intensity)` of the lines of the CLI's document.
fn cli_lines(main: &Path, blank: Option<&Path>) -> (Vec<(f64, f64)>, Value) {
    let mut args: Vec<String> = vec![
        "spectrum".into(),
        "get".into(),
        main.to_string_lossy().into(),
    ];
    args.extend(["--rt", "3.5,4.5", "--minus-rt", "1,2"].map(String::from));
    if let Some(b) = blank {
        args.extend(["--minus".to_string(), b.to_string_lossy().into()]);
    }
    let o = mzlab_cli::execute(&args);
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    let pts = v["points"].as_array().unwrap().iter();
    let lines = pts.map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()));
    (lines.collect(), v["evidence"]["minus"]["bg"].clone())
}

fn same_as_cli(answer: &str, main: &Path, blank: Option<&Path>) {
    let v: Value = serde_json::from_str(answer).unwrap();
    let col = |k: &str| {
        v[k].as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<_>>()
    };
    let (lines, bg) = cli_lines(main, blank);
    assert_eq!(
        col("mz").into_iter().zip(col("y")).collect::<Vec<_>>(),
        lines
    );
    assert_eq!(v["bg"], bg);
    // the flat ion is gone, the ion of the main window is kept
    assert!(
        !lines.is_empty()
            && lines
                .iter()
                .all(|l| (l.0 - 250.1).abs() < 0.03 || l.1 == 0.0),
        "{answer:.300}"
    );
}

#[test]
fn the_background_of_a_profile_level_is_subtracted_before_any_spectrum_was_shown() {
    let dir = tempfile::tempdir().unwrap();
    let path = |n: &str| -> PathBuf { dir.path().join(n) };
    std::fs::write(path("main.mzML"), profile_mzml(9000.0)).unwrap();
    std::fs::write(path("blank.mzML"), profile_mzml(0.0)).unwrap();
    let (st, fids) = app(dir.path(), &["main.mzML", "blank.mzML"]);
    let ask = |bgk: u32| {
        text(
            &st,
            "specbg",
            json!({"slot": 0, "path": "/api/spectrum", "query": query(bgk)}),
        )
    };
    let steps = |slot: usize| {
        text(
            &st,
            "mzmlroute",
            json!({"slot": slot, "fid": fids[slot], "path": "steps", "query": ""}),
        )
    };
    assert_eq!((ask(0), ask(1)), (String::new(), String::new()));
    assert_eq!(steps(0), "");
    let own = ask(0);
    same_as_cli(&own, &path("main.mzML"), None);
    assert_eq!(ask(1), "", "the blank was not read yet");
    steps(1);
    same_as_cli(&ask(1), &path("main.mzML"), Some(&path("blank.mzML")));
    wasm_matches(dir.path(), &path("main.mzML"), &own);
}

/// The engine `.wasm` gives the same text when `MZLAB_WASM_PKG` points at its package.
fn wasm_matches(dir: &Path, file: &Path, own: &str) {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let plan = json!([
        {"op": "idxopen", "slot": 0, "name": "main.mzML"},
        {"op": "specbg", "slot": 0, "query": query(0)},
        {"op": "mzmlroute", "slot": 0, "path": "steps", "query": ""},
        {"op": "specbg", "slot": 0, "query": query(0)},
    ]);
    let plan_file = dir.join("plan_bg_profile.json");
    std::fs::write(&plan_file, plan.to_string()).unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .args([
            Path::new(&pkg),
            &dir.join("idx").join("main.mzML.mzidx"),
            file,
            &plan_file,
        ])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    let got: Vec<_> = wasm[1..].iter().map(|w| w["s"].as_str().unwrap()).collect();
    assert_eq!(got, ["", "", own]);
}
