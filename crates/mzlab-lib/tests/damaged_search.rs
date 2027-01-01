//! A damaged library is dropped, counted and reported in `skipped` while the intact ones still answer (EI and LC searches); when nothing usable is left the
//! search is an error. A byte flipped in a table or peak block makes a library open and then fail on read: the test looks for such a byte instead of hard-coding one.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::Library;
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::Value;

const A: ([f64; 5], [f64; 5]) = (
    [51.0, 65.0, 77.0, 91.0, 92.0],
    [60.0, 120.0, 250.0, 999.0, 400.0],
);

fn spectrum(name: &str, prec: f64, ei: bool) -> Spectrum {
    Spectrum {
        prec,
        pol: 1,
        mz: A.0.to_vec(),
        it: A.1.to_vec(),
        meta: Meta {
            name: name.into(),
            inchikey: format!("{:A<14}-BBBBBBBBBB-N", name.to_uppercase()),
            accession: format!("ACC-{name}"),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei,
        isolation: None,
    }
}

fn build(name: &str, prec: f64, ei: bool) -> Vec<u8> {
    build_in_memory(&[spectrum(name, prec, ei)], BuildOpts::default())
        .unwrap()
        .0
}

fn set(files: Vec<Vec<u8>>) -> LibSet<Vec<u8>> {
    LibSet::new(
        files
            .into_iter()
            .map(|f| Library::open(f, 1 << 20).unwrap())
            .collect(),
    )
    .unwrap()
}

fn request(ei: bool) -> String {
    let prec = if ei {
        String::new()
    } else {
        "\"prec\":300.0,".into()
    };
    format!(
        "{{\"ei\":{ei},{prec}\"mz\":{:?},\"it\":{:?},\"tol\":0.5,\"tol_unit\":\"da\"}}",
        A.0, A.1
    )
}

/// A copy of `good` with one byte flipped that still opens but makes `request` fail on a read.
fn damaged_like(good: &[u8], other: &[u8], ei: bool) -> Vec<u8> {
    for i in 0..good.len() {
        let mut f = good.to_vec();
        f[i] ^= 0xFF;
        let Ok(lib) = Library::open(f.clone(), 1 << 20) else {
            continue;
        };
        let other = Library::open(other.to_vec(), 1 << 20).unwrap();
        let alone = LibSet::new(vec![lib]).unwrap();
        if match_text(&alone, &request(ei)).is_err() {
            drop(other);
            return f;
        }
    }
    panic!("no byte of the file makes it open and then fail");
}

fn check(ei: bool) {
    let prec = if ei { 0.0 } else { 300.0 };
    let (good, other) = (build("good", prec, ei), build("other", prec, ei));
    let bad = damaged_like(&other, &good, ei);
    let s = set(vec![good.clone(), bad.clone()]);
    let v: Value = serde_json::from_str(&match_text(&s, &request(ei)).unwrap()).unwrap();
    // the EI scan drops the damaged entry (the library stays listed as intact), the LC search the damaged library
    let want = if ei {
        serde_json::json!({"libraries": [], "entries": 1})
    } else {
        serde_json::json!({"libraries": [1], "entries": 0})
    };
    assert_eq!(v["skipped"], want);
    let found: Vec<&str> = v["compounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(found, ["good"], "the intact library still answers");
    // every library damaged: nothing usable is left, an error and no document
    let all = set(vec![bad.clone(), bad]);
    assert!(match_text(&all, &request(ei)).is_err());
    // an intact set reports nothing skipped
    let ok = set(vec![good, build("other", prec, ei)]);
    let v: Value = serde_json::from_str(&match_text(&ok, &request(ei)).unwrap()).unwrap();
    assert_eq!(
        v["skipped"],
        serde_json::json!({"libraries": [], "entries": 0})
    );
}

#[test]
fn ei_search_skips_a_damaged_library_and_reports_it() {
    check(true);
}

#[test]
fn lc_search_skips_a_damaged_library_and_reports_it() {
    check(false);
}

/// Whatever byte of the second library is flipped, the intact one answers: metadata and the fragment index are read after the hits are found, and damage
/// there must not take the whole search with it. A library listed in `skipped` shows none of its hits.
#[test]
fn one_flipped_byte_anywhere_never_stops_the_intact_library() {
    for (ei, analogs) in [(false, false), (false, true), (true, false)] {
        let prec = if ei { 0.0 } else { 300.0 };
        let (good, other) = (build("good", prec, ei), build("other", prec, ei));
        let req = request(ei).replacen('{', &format!("{{\"analogs\":{analogs},"), 1);
        let mut skipped = 0;
        for i in 0..other.len() {
            let mut bad = other.clone();
            bad[i] ^= 0xFF;
            let (Ok(a), Ok(b)) = (
                Library::open(good.clone(), 1 << 20),
                Library::open(bad, 1 << 20),
            ) else {
                continue;
            };
            let s = LibSet::new(vec![a, b]).unwrap();
            let text = match_text(&s, &req).unwrap_or_else(|e| panic!("byte {i}, ei {ei}: {e}"));
            let v: Value = serde_json::from_str(&text).unwrap();
            let found = v["compounds"].as_array().unwrap();
            assert!(found.iter().any(|c| c["name"] == "good"), "byte {i}");
            if v["skipped"]["libraries"] == serde_json::json!([1]) {
                skipped += 1;
                assert_eq!(found.len(), 1, "byte {i}: hits of a skipped library");
            }
        }
        assert!(ei || skipped > 0, "no flipped byte left the library out");
    }
}
