//! `signals/1` on invented files: the largest areas in the order of their time, the count of all, the same text for the same file.

use super::signals_json;
use crate::recipe::Recipe;
use crate::store::{write_file, Origin, Slice};
use crate::table::FileFeatures;
use mzlab_core::json::{parse, Value};

/// A file of signals `(mz, rt, area)`.
fn stored(rows: &[(f64, f32, f64)]) -> Vec<u8> {
    let n = rows.len();
    let f = FileFeatures {
        dt: 1.0,
        mz: rows.iter().map(|r| r.0).collect(),
        rt: rows.iter().map(|r| r.1).collect(),
        area: rows.iter().map(|r| r.2).collect(),
        left: vec![0.0; n],
        right: vec![0.0; n],
        apex: vec![0; n],
        scan_lo: vec![0; n],
        scan_hi: vec![0; n],
        height: vec![1.0; n],
        npts: vec![5; n],
        flags: vec![0; n],
        iso_group: vec![0; n],
        charge: vec![0; n],
        shape: vec![0.0; n],
        snr: vec![0.0; n],
        fwhm: vec![0.0; n],
        asym: vec![0.0; n],
        gaps: vec![0; n],
        qreason: vec![0; n],
        ms2_n: vec![0; n],
        purity: vec![0.0; n],
        area_win: vec![0.0; n],
        family_id: vec![0; n],
        role: vec![0; n],
        alt: vec![0; n],
        ..FileFeatures::default()
    };
    let o = Origin {
        inputs: vec![("run_a.mzML".into(), "a".into())],
        ..Origin::default()
    };
    write_file(&f, &Recipe::default(), &o)
}

fn doc(bytes: &[u8], most: usize) -> Value {
    let text = signals_json(&mut Slice(bytes), bytes.len() as u64, most).unwrap();
    parse(text.as_bytes()).unwrap()
}

fn numbers(v: &Value, k: &str) -> Vec<f64> {
    v.get(k)
        .unwrap()
        .arr()
        .iter()
        .map(|x| x.f64().unwrap())
        .collect()
}

#[test]
fn the_largest_areas_come_in_the_order_of_their_time() {
    let b = stored(&[
        (100.0, 9.0, 5e5),
        (150.0, 4.0, 1e3),
        (200.0, 2.5, 7e6),
        (250.0, 6.0, 5e5),
    ]);
    let v = doc(&b, 3);
    assert_eq!(v.get("file").and_then(|f| f.str()), Some("run_a.mzML"));
    assert_eq!(v.get("count").and_then(|c| c.f64()), Some(4.0));
    assert_eq!(numbers(&v, "mz"), [200.0, 250.0, 100.0]);
    assert_eq!(numbers(&v, "rt"), [2.5, 6.0, 9.0]);
    assert_eq!(numbers(&v, "area"), [7e6, 5e5, 5e5]);
}

#[test]
fn a_file_without_signals_and_a_file_of_another_kind() {
    let v = doc(&stored(&[]), 10);
    assert_eq!(v.get("count").and_then(|c| c.f64()), Some(0.0));
    assert!(numbers(&v, "mz").is_empty());
    let other = b"not a file of signals";
    assert!(signals_json(&mut Slice(other), other.len() as u64, 10).is_err());
}

#[test]
fn small_areas_are_not_rounded_to_zero() {
    let v = doc(&stored(&[(100.0, 1.0, 0.0412345678), (150.0, 2.0, 0.5)]), 0);
    assert!(numbers(&v, "area").is_empty());
    let v = doc(&stored(&[(100.0, 1.0, 0.0412345678), (150.0, 2.0, 0.5)]), 9);
    assert_eq!(numbers(&v, "area"), [0.041235, 0.5]);
}
