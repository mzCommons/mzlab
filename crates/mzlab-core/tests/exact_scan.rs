//! `/api/nearest_scan?exact=1`: a scan found again by its identity (time, `native` or `scank`, polarity, sample), the one scan or all `null`;
//! without `exact` the nearest scan answers as before. Synthetic mzML with tied times and a repeated id.
#![allow(clippy::indexing_slicing)]

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::upload::prepare;
use serde_json::Value;

/// (id, level, rt, polarity): two scans at 0.2 min with different ids and polarities, two at 0.3 with the same id.
const SCANS: [(&str, u8, f64, i8); 8] = [
    ("scan=1", 1, 0.1, 1),
    ("scan=2", 1, 0.2, 1),
    ("scan=3", 1, 0.2, -1),
    ("scan=4", 2, 0.25, 1),
    ("scan=5", 1, 0.3, 1),
    ("scan=5", 1, 0.3, 1),
    ("scan=7", 1, 0.4, 1),
    ("scan=8", 1, 0.5, -1),
];

fn routes() -> Routes<Vec<u8>> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(SCANS.len()).unwrap();
    for (i, &(id, level, rt, polarity)) in SCANS.iter().enumerate() {
        w.spectrum(&Spectrum {
            index: i,
            id: id.into(),
            level,
            rt,
            polarity,
            filter: format!("{} ms", if polarity > 0 { "+" } else { "-" }),
            mz: vec![100.0 + i as f64, 200.0],
            intensity: vec![10.0, 20.0],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    // the writer never repeats an id, but files of other programs do: put the repeat back
    let written = String::from_utf8(w.finish().unwrap()).unwrap();
    assert!(written.contains("id=\"scan=5 (2)\""));
    let b = written
        .replace("id=\"scan=5 (2)\"", "id=\"scan=5\"")
        .into_bytes();
    let p = prepare(&mut b.clone(), b.len() as u64, "s.mzML").unwrap();
    let idx = build_mzml_to_vec(&p.table, &b, 64 << 20).unwrap().0;
    let n = idx.len() as u64;
    Routes::new(Index::open(idx, n).unwrap())
}

fn get(r: &mut Routes<Vec<u8>>, path: &str, q: &str) -> Value {
    serde_json::from_str(&r.handle(path, &Query::parse(q)).unwrap().unwrap()).unwrap()
}

fn exact(r: &mut Routes<Vec<u8>>, q: &str) -> Value {
    get(r, "/api/nearest_scan", &format!("k=0&level=1&exact=1&{q}"))
}

fn none(v: &Value) -> bool {
    v["si"].is_null() && v["sid"].is_null() && v["rt"].is_null()
}

#[test]
fn the_identity_picks_one_of_two_scans_at_the_same_time() {
    let mut r = routes();
    // the nearest lookup takes the earlier of the two; the exact one takes the one asked for
    assert_eq!(
        get(&mut r, "/api/nearest_scan", "k=0&level=1&rt=0.2")["sid"],
        1
    );
    let v = exact(&mut r, "rt=0.2&native=scan%3D3");
    assert_eq!(
        (&v["si"], &v["sid"], v["rt"].as_f64()),
        (&Value::from(2), &Value::from(2), Some(0.2))
    );
    // the polarity is checked, not chosen
    assert!(none(&exact(&mut r, "rt=0.2&native=scan%3D3&polarity=1")));
    assert_eq!(
        exact(&mut r, "rt=0.2&native=scan%3D3&polarity=-1")["sid"],
        2
    );
}

#[test]
fn no_identity_a_wrong_time_or_a_repeated_id_is_never_answered() {
    let mut r = routes();
    assert!(none(&exact(&mut r, "rt=0.2")), "a time alone is a tie");
    assert!(
        none(&exact(&mut r, "rt=0.21&native=scan%3D3")),
        "the time must be the scan's"
    );
    assert!(
        none(&exact(&mut r, "rt=0.3&native=scan%3D5")),
        "two scans with the id"
    );
    assert!(none(&exact(&mut r, "rt=0.2&native=scan%3D99")));
    let q = Query::parse("k=0&level=1&exact=1&native=scan%3D3");
    assert!(
        r.handle("/api/nearest_scan", &q).unwrap().is_none(),
        "no time: not answered"
    );
}

#[test]
fn a_reader_number_is_not_a_scan_id_and_the_sample_is_checked() {
    let mut r = routes();
    // an mzML scan has no reader number: `scank=2` must not read as `sid` 2 or as the third scan
    assert!(none(&exact(&mut r, "rt=0.2&scank=2")));
    assert_eq!(exact(&mut r, "rt=0.2&native=scan%3D2&sample=0")["sid"], 1);
    assert!(none(&exact(&mut r, "rt=0.2&native=scan%3D2&sample=1")));
    let e = r
        .handle(
            "/api/nearest_scan",
            &Query::parse("k=0&exact=1&rt=0.2&scank=-1"),
        )
        .unwrap_err();
    assert_eq!(e.key, "err.request.badNumber");
}

#[test]
fn si_is_the_place_in_the_list_the_request_selects() {
    let mut r = routes();
    let list = get(&mut r, "/api/scanlist", "k=0&level=1&filt=%2B%20ms");
    let sids = list["sid"].as_array().unwrap();
    let v = exact(&mut r, "rt=0.4&native=scan%3D7&filter=%2B%20ms");
    let si = v["si"].as_u64().unwrap() as usize;
    assert_eq!(sids[si], v["sid"]);
    // the level is part of the request: scan 4 is MS2
    assert!(none(&exact(&mut r, "rt=0.25&native=scan%3D4")));
    let ms2 = get(
        &mut r,
        "/api/nearest_scan",
        "k=0&level=2&exact=1&rt=0.25&native=scan%3D4",
    );
    assert_eq!(ms2["sid"], 3);
}
