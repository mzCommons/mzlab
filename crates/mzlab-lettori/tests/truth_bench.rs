//! The Rosina bench (docs/studies/ROSINA.md F) tried on files built here: a truth `verita/1` made from the data that wrote an mzML must give `L`/`P` for the reader of the module `aperti`,
//! and a truth that differs by more than the tolerance must give a defect at the right level. Public CI: no real data.
#![cfg(feature = "aperti")]

mod common;
#[path = "common/truth.rs"]
mod truth;

use common::*;
use mzlab_core::numpress::Np;
use serde_json::{json, Value};
use truth::{compare, Outcome, Tol};

/// The truth the data that wrote the file gives, in the shape of `verita/1`.
fn truth_of(scan: &[Scan]) -> Value {
    let sc: Vec<Value> = scan
        .iter()
        .enumerate()
        .map(|(k, x)| {
            json!({
                "id": format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
                "rt_min": x.rt_min, "livello": x.level, "polarita": 1,
                "precursore_mz": x.precursor, "profilo": false,
                "n_punti": x.mz.len(), "tic": x.intensities.iter().sum::<f64>()
            })
        })
        .collect();
    let mut points = serde_json::Map::new();
    for k in [0, scan.len() / 2, scan.len() - 1] {
        points.insert(
            k.to_string(),
            json!({"mz": scan[k].mz, "intensita": scan[k].intensities}),
        );
    }
    json!({
        "schema": "verita/1",
        "file": {"nome": "sintetico.mzML"},
        "conteggi": {"spettri": {"ms1": scan.iter().filter(|s| s.level == 1).count(), "ms2": scan.iter().filter(|s| s.level == 2).count()}, "cromatogrammi": {}},
        "scansioni": sc,
        "punti": points,
        "cromatogrammi": [],
        "metadati": {"mzml:run@startTimeStamp": {"valore": "2024-03-05T10:11:12Z", "metodo": "origin.file_created"}}
    })
}

/// Numpress rounds: the bench is run with the tolerances the codec allows (the real corpus uses `Tol::HR` and `Tol::LR`).
const TOL: Tol = Tol {
    mz_ppm: None,
    mz_da: 1e-3,
    rt_min: 1e-4,
    intensita_rel: 1e-3,
    cromatogramma_rel: 1e-6,
};

fn open_file(scan: &[Scan]) -> Box<dyn mzlab_core::readers::Reader> {
    // the mzML of another program has no `method/1`; the one the bench is tried on carries the document, as an mzML written by mzLab does
    let method = r#"{"schema":"method/1","origin":{"file_created":"2024-03-05T10:11:12Z"}}"#;
    open(mzml_di(
        scan,
        Cod::Np {
            intensities: Np::Slof,
            zlib: false,
        },
        Some(method),
    ))
}

#[test]
fn a_correct_truth_has_no_defects() {
    let scan = scans();
    let mut l = open_file(&scan);
    let r = compare(&mut *l, &truth_of(&scan), 0, TOL, "sintetico");
    assert!(r.defects().is_empty(), "{:?}", r.defects());
    // the truth has no chromatograms: F4 is declared missing, so the file is `P`, never `L`
    assert_eq!(r.outcome(), "P", "{:?}", r.levels);
    assert!(r.missing().iter().any(|m| m.starts_with("F4")));
    truth::write_report(&[r]);
}

#[test]
fn an_mz_out_of_tolerance_is_an_f3_defect() {
    let scan = scans();
    let mut v = truth_of(&scan);
    v["punti"]["0"]["mz"][3] = json!(scan[0].mz[3] + 0.5);
    let mut l = open_file(&scan);
    let r = compare(&mut *l, &v, 0, TOL, "sintetico");
    assert!(
        matches!(r.levels[3], ("F3", Outcome::Defect(_))),
        "{:?}",
        r.levels
    );
    assert_eq!(r.outcome(), "DIFETTO");
}

#[test]
fn a_wrong_count_or_time_are_f1_and_f2_defects() {
    let scan = scans();
    let mut l = open_file(&scan);
    let mut v = truth_of(&scan);
    v["conteggi"]["spettri"]["ms2"] = json!(99);
    v["scansioni"][1]["rt_min"] = json!(7.0);
    let r = compare(&mut *l, &v, 0, TOL, "sintetico");
    assert!(
        matches!(r.levels[1], ("F1", Outcome::Defect(_))),
        "{:?}",
        r.levels
    );
    assert!(
        matches!(r.levels[2], ("F2", Outcome::Defect(_))),
        "{:?}",
        r.levels
    );
}

#[test]
fn a_different_metadata_field_is_an_f5_defect() {
    let scan = scans();
    let mut l = open_file(&scan);
    let mut v = truth_of(&scan);
    v["metadati"]["mzml:run@startTimeStamp"]["valore"] = json!("1999-01-01T00:00:00Z");
    let r = compare(&mut *l, &v, 0, TOL, "sintetico");
    let Outcome::Defect(d) = &r.levels[5].1 else {
        panic!("{:?}", r.levels)
    };
    assert!(d.iter().any(|x| x.contains("1999")), "{d:?}");
}

#[test]
fn a_field_without_path_is_not_a_defect_but_missing() {
    let scan = scans();
    let mut l = open_file(&scan);
    let mut v = truth_of(&scan);
    v["metadati"] = json!({"mzml:analyzer": {"valore": "orbitrap"}});
    let r = compare(&mut *l, &v, 0, TOL, "sintetico");
    let Outcome::Missing(m) = &r.levels[5].1 else {
        panic!("{:?}", r.levels)
    };
    assert!(m[0].contains("not mapped"), "{m:?}");
}

#[test]
fn normalization_folds_spaces_and_the_path_follows_indices() {
    assert_eq!(truth::normalize("  Q   Exactive\tPlus "), "Q Exactive Plus");
    let d = json!({"ms": {"periodi": [{"nome": "a"}, {"nome": "b"}]}});
    assert_eq!(
        truth::json_path(&d, "ms.periodi[1].nome"),
        Some(&json!("b"))
    );
    assert_eq!(truth::json_path(&d, "ms.assente"), None);
}

static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

fn test_path(rel: &str) -> Option<std::path::PathBuf> {
    ROOT.get().map(|r| r.join(rel)).filter(|p| p.exists())
}

/// `corpus` finds the truth under `verita-test/rosina/verita/`, the native file under `dati/formati/` with the same relative path, opens it and compares.
#[test]
fn the_corpus_walks_a_built_folder() {
    let root = std::env::temp_dir().join(format!("rosina-banco-{}", std::process::id()));
    let scan = scans();
    let method = r#"{"schema":"method/1","origin":{"file_created":"2024-03-05T10:11:12Z"}}"#;
    let native = root.join("dati/formati/aperti/prova/campione.mzML");
    std::fs::create_dir_all(native.parent().unwrap()).unwrap();
    std::fs::write(
        &native,
        mzml_di(
            &scan,
            Cod::Np {
                intensities: Np::Slof,
                zlib: false,
            },
            Some(method),
        ),
    )
    .unwrap();
    let vdir = root.join("verita-test/rosina/verita/aperti/prova");
    std::fs::create_dir_all(&vdir).unwrap();
    let mut v = truth_of(&scan);
    // the rounding of the numpress codec: m/z by Da, intensities within 1e-3 of the maximum
    v["tolleranza"] = json!({"mz_ppm": null, "mz_da": 1e-3, "intensita_rel": 1e-3});
    std::fs::write(vdir.join("campione.mzML.verita.json"), v.to_string()).unwrap();
    ROOT.set(root.clone()).unwrap();
    let dir = test_path("verita-test/rosina/verita").unwrap();
    let files = truth::truths_in(&dir);
    assert_eq!(files.len(), 1);
    let v = truth::read(&files[0]).unwrap();
    assert!(v["tolleranza"].is_object());
    let n = test_path("dati/formati/aperti/prova/campione.mzML").unwrap();
    assert!(n.is_file());
    truth::corpus("aperti", |r| r.ends_with(".mzML"), Tol::LR, test_path);
    assert_eq!(truth::tolerance_of(&v, Tol::HR).mz_da, 1e-3);
    std::fs::remove_dir_all(root).unwrap();
}

/// The truth that `tools/rosina/verita.py` made of the synthetic mzML of `tests/rosina/` agrees with the mzML parser of the core (the two readers of the same file): the Python tool
/// and the Rust bench speak of the same numbers.
#[test]
fn the_truth_of_verita_py_agrees_with_the_mzml_parser() {
    use mzlab_core::mzml::{self, Item};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rosina");
    let v = truth::read(&dir.join("sintetico.verita.json")).unwrap();
    let (mut spectra, mut croms) = (Vec::new(), Vec::new());
    mzml::parse(
        std::io::BufReader::new(std::fs::File::open(dir.join("sintetico.mzML")).unwrap()),
        |it| match it {
            Item::Spectrum(s) => spectra.push(s),
            Item::Chromatogram(c) => croms.push(c),
            _ => {}
        },
    )
    .unwrap();
    let sc = v["scansioni"].as_array().unwrap();
    assert_eq!(sc.len(), spectra.len());
    assert_eq!(v["cromatogrammi"].as_array().unwrap().len(), croms.len());
    for (t, s) in sc.iter().zip(&spectra) {
        assert!((t["rt_min"].as_f64().unwrap() - s.rt).abs() < 1e-9, "RT");
        assert_eq!(t["livello"].as_u64(), Some(u64::from(s.level)));
        assert_eq!(t["n_punti"].as_u64(), Some(s.mz.len() as u64));
        assert_eq!(t["polarita"].as_i64(), Some(i64::from(s.polarity)));
        assert_eq!(t["precursore_mz"].as_f64(), s.precursor);
    }
    for (k, p) in v["punti"].as_object().unwrap() {
        let s = &spectra[k.parse::<usize>().unwrap()];
        for (i, m) in p["mz"].as_array().unwrap().iter().enumerate() {
            assert_eq!(m.as_f64(), Some(s.mz[i]));
            assert_eq!(p["intensita"][i].as_f64(), Some(s.intensity_f64(i)));
        }
    }
    for (t, c) in v["cromatogrammi"].as_array().unwrap().iter().zip(&croms) {
        assert_eq!(t["n"].as_u64(), Some(c.intensity.len() as u64));
        let summed: f64 = c.intensity.iter().sum();
        assert!((t["somma"].as_f64().unwrap() - summed).abs() <= 1e-6 * summed.abs().max(1.0));
    }
}
