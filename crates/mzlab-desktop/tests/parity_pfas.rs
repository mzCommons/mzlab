//! The op `pfas` of the desktop engine (Statistics, high resolution: the PFAS panel) gives the bytes of `mzlab-cli table pfas --json` on the same invented feature table and the
//! same invented negative-ion MS2 (the site leg is `tests/test_pfas_wasm.py`). The file is registered and indexed as the page does; the panel names a file by its slot, so the
//! mzML is called `0.mzML` and the CLI prints the same `file` as the app.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_desktop::State;
use serde_json::{json, Value};

const F: f64 = 18.99840316273;
const PREC: f64 = 412.9664;
const TABLE: &str = "id,mz,rt\n1,412.9664,5.0\n2,301.1234,3.0\n";

fn anion(n: u32) -> f64 {
    f64::from(n) * 12.0 + f64::from(2 * n + 1) * F + 0.000548579909
}

fn spec(index: usize, level: u8, rt: f64, peaks: &[(f64, f32)]) -> Spectrum {
    Spectrum {
        index,
        id: format!("scan={}", index + 1),
        level,
        rt,
        polarity: -1,
        precursor: (level == 2).then_some(PREC),
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1).collect(),
        ..Spectrum::default()
    }
}

fn mzml() -> Vec<u8> {
    let h = Header {
        run: "pfas".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &h).unwrap();
    w.open_spectra(3).unwrap();
    let rich = [
        (anion(1), 30.0),
        (anion(2), 40.0),
        (anion(3), 100.0),
        (anion(4), 60.0),
        (PREC - 43.98983, 80.0),
    ];
    w.spectrum(&spec(0, 1, 5.0, &[(PREC, 1e6)])).unwrap();
    w.spectrum(&spec(1, 2, 5.05, &[(anion(1), 40.0), (250.1234, 100.0)]))
        .unwrap();
    w.spectrum(&spec(2, 2, 5.10, &rich)).unwrap();
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn the_app_and_the_cli_write_the_same_bytes() {
    let d = tempfile::tempdir().unwrap();
    let (mzml_path, table_path) = (d.path().join("0.mzML"), d.path().join("t.csv"));
    std::fs::write(&mzml_path, mzml()).unwrap();
    std::fs::write(&table_path, TABLE).unwrap();
    let st = State::new();
    st.set_data_folder(d.path().join("app"));
    st.set_index_folder(d.path().join("idx")).unwrap();
    let (fid, _) = st.pick(mzml_path.clone()).unwrap();
    let r = |op: &str, p: Value| st.rpc(op, &p, &[]).map(text);
    r("lr_put", json!({"name": "0.mzML", "fid": fid})).unwrap();
    r("lr_index", json!({"name": "0.mzML"})).unwrap();
    r("idxopen", json!({"slot": 0, "name": "0.mzML"})).unwrap();
    for (set, params) in [
        (None, json!({})),
        (Some("min_rel=50"), json!({"min_rel": 50})),
    ] {
        let mut args: Vec<String> = [
            "table",
            "pfas",
            table_path.to_str().unwrap(),
            "--ms2",
            mzml_path.to_str().unwrap(),
            "--json",
        ]
        .map(String::from)
        .to_vec();
        args.extend(
            set.iter()
                .flat_map(|s| ["--set".to_string(), s.to_string()]),
        );
        let cli = mzlab_cli::execute(&args);
        assert_eq!(cli.code, 0, "{}", cli.stderr);
        let cli = String::from_utf8(cli.stdout).unwrap();
        let cli = cli.trim_end_matches('\n');
        let app = r("pfas", json!({"params": params.to_string(), "table": TABLE, "slots": [0], "names": ["0.mzML"]})).unwrap();
        assert_eq!(app, cli, "the app writes the bytes of the CLI ({set:?})");
        let doc: Value = serde_json::from_str(&app).unwrap();
        assert_eq!(doc["features"][0]["formula"], "C8F15O2");
        assert_eq!(doc["features"][0]["ms2"]["scan"], 3);
        assert!(doc["features"][1]["ms2"].is_null());
    }
    // a feature table with no row is the CLI's `err.pfas.empty`
    let e = r(
        "pfas",
        json!({"params": "{}", "table": "id,mz,rt\n", "slots": [0], "names": ["0.mzML"]}),
    )
    .unwrap_err();
    assert_eq!(e.key, "err.pfas.empty");
}
