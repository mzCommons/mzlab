//! `samples::propose_explained`: the parts of the name that decided each field, and the check that the values are the ones of `propose`.

use mzlab_core::samples::{self, from_json, propose};
use serde_json::Value;

/// The names of `tools/project_reference.py` (the parity table of `guess_sample`), all of them.
fn generated() -> Vec<String> {
    let heads = [
        "",
        "s_",
        "Sample-",
        "std_",
        "STD",
        "stds ",
        "calib_",
        "standard-",
        "cal",
        "taratura_",
        "curva ",
        "blank",
        "BLK_",
        "bianco_",
        "mrm-",
        "full_",
        "x",
    ];
    let cores = [
        "t0", "t7.5", "t30", "t7,5", "5", "0.5", "10", "120min", "2h", "1d", "3days", "3day",
        "2 ore", "4gg", "1giorno", "2giorni", "30 min", "7_2ppm", "5ppm", "0.5ppm", "10mgL",
        "5_ug-L", "2 mg/L", "3p5ppb", "1ng/mL", "1,5 ppt", "5 g/l", "2mg/l-1", "4 mgml", "9µg/L",
        "8μg/l", "1d2", "t5m", "5ms", "20 xyz", "", "12", "3.", "3,",
    ];
    let tails = ["", "_1", "-2", " rep", "_t3", "ppm", "_A", "5", "mgL"];
    let exts = ["", ".mzML", ".MZML", ".raw", ".d", ".wiff"];
    let mut out = vec![];
    for h in heads {
        for c in cores {
            for t in tails {
                out.extend(exts.iter().map(|e| format!("{h}{c}{t}{e}")));
            }
        }
    }
    out
}

/// The spans of a name as (field, text) pairs.
fn spans(files: &[&str]) -> Vec<Vec<(String, String)>> {
    let v: Vec<(String, String, String)> = files
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    samples::propose_explained(&v)
        .into_iter()
        .zip(files)
        .map(|(p, n)| {
            let ch: Vec<char> = n.chars().collect();
            p.positions
                .iter()
                .map(|q| (q.field.to_string(), ch[q.start..q.end].iter().collect()))
                .collect()
        })
        .collect()
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn spans_say_which_part_of_the_name_decided() {
    let got = spans(&[
        "/data/run1/X_TiO2_t005min.mzML",
        "Y_TiO2_90 s(2).mzML",
        "X_TiO2_t010min",
        "bianco_solv.mzML",
        "std_7_2ppm.mzML",
        "std_5.mzML",
        "QC_1.mzML",
        "X_dark.mzML",
        "X_infusion.mzML",
        "sample.mzML",
    ]);
    assert_eq!(
        got[0],
        pairs(&[
            ("kind", "t005min"),
            ("time", "t005min"),
            ("series", "X_TiO2")
        ])
        .into_iter()
        .skip(1)
        .collect::<Vec<_>>()
    );
    assert_eq!(
        got[1],
        pairs(&[("time", "90 s"), ("series", "Y_TiO2"), ("replicate", "(2)")])
    );
    assert_eq!(got[2], pairs(&[("time", "t010min"), ("series", "X_TiO2")]));
    assert_eq!(got[3], pairs(&[("kind", "bianco"), ("blank_kind", "solv")]));
    assert_eq!(
        got[4],
        pairs(&[("kind", "std"), ("concentration", "7_2ppm")])
    );
    assert_eq!(got[5], pairs(&[("kind", "std"), ("concentration", "5")]));
    assert_eq!(got[6], pairs(&[("kind", "QC")]));
    assert_eq!(got[7], pairs(&[("kind", "dark")]));
    assert_eq!(got[8], pairs(&[("kind", "infusion")]));
    assert_eq!(got[9], pairs(&[]));
}

#[test]
fn a_unit_per_ml_has_its_place_in_the_name() {
    let v = [("std_5ng_mL_1".to_string(), "ab".to_string(), String::new())];
    let e = &samples::propose_explained(&v)[0];
    let at = e.positions.iter().find(|p| p.field == "concentration");
    assert_eq!(at.map(|p| (p.start, p.end)), Some((4, 10)));
    assert_eq!(
        (e.sample.conc, e.sample.unit.as_deref()),
        (Some(5.0), Some("ngml"))
    );
}

#[test]
fn spans_never_change_the_values_and_stay_inside_the_name() {
    let names = generated();
    assert!(names.len() > 30000);
    let v: Vec<(String, String, String)> = names
        .iter()
        .map(|n| (n.clone(), "ab".to_string(), String::new()))
        .collect();
    let plain = propose(&v);
    let explained = samples::propose_explained(&v);
    assert_eq!(plain.len(), explained.len());
    for ((p, e), n) in plain.iter().zip(&explained).zip(&names) {
        assert_eq!(p, &e.sample, "{n:?}");
        let len = n.chars().count();
        for q in &e.positions {
            assert!(q.start < q.end && q.end <= len, "{n:?} {q:?}");
        }
    }
}

#[test]
fn route_with_spans() {
    let input = r#"{"files":[{"name":"X_t5.mzML","sha256":"ab"}]}"#;
    let out = samples::route("propose_explained", input).unwrap();
    assert!(
        out.starts_with("{\"samples\":{\"schema\":\"samples/1\",\"columns\":[],\"samples\":["),
        "{out}"
    );
    assert!(
        out.ends_with(",\"positions\":[[{\"field\":\"time\",\"end\":4,\"start\":2}]]}"),
        "{out}"
    );
    let doc: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        samples::to_json(&from_json(doc["samples"].to_string().as_bytes()).unwrap()),
        samples::route("propose", input).unwrap()
    );
}
