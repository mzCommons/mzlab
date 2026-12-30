//! The request member `mode` of `libmatch/1`: «exact» is the identity search, «analog» looks only for shifted spectra and names the shift.

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

const MZ_B: [f64; 6] = [70.1, 90.2, 110.3, 130.4, 180.5, 200.6];
const IT_B: [f64; 6] = [500.0, 200.0, 800.0, 300.0, 1000.0, 400.0];
const OXYGEN: f64 = 15.9949;

fn set() -> LibSet<Vec<u8>> {
    let sp = |name: &str, prec: f64| Spectrum {
        prec,
        pol: 1,
        mz: MZ_B.to_vec(),
        it: IT_B.to_vec(),
        meta: Meta {
            name: name.into(),
            inchikey: "BBBBBBBBBBBBBB-BBBBBBBBBB-N".into(),
            accession: format!("ACC-{name}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    };
    let (b, _) = build_in_memory(&[sp("Beta", 300.2)], BuildOpts::default()).unwrap();
    LibSet::new(vec![Library::open(b, CACHE_BYTES).unwrap()]).unwrap()
}

/// A query with the library spectrum's peaks, those above 150 moved by +O.
fn request(prec: f64, shifted: bool, mode: Option<&str>) -> String {
    let mz: Vec<f64> = MZ_B
        .iter()
        .map(|m| {
            if shifted && *m > 150.0 {
                m + OXYGEN
            } else {
                *m
            }
        })
        .collect();
    let mut r = json!({"prec": prec, "pol": 1, "mz": mz, "it": IT_B, "tol": 10, "frag_da": 0.01, "mask": 1});
    if let Some(m) = mode {
        r["mode"] = json!(m);
    }
    r.to_string()
}

fn spectra(text: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(text).unwrap();
    v["compounds"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c["spectra"].as_array().unwrap().clone())
        .collect()
}

#[test]
fn analog_mode_finds_the_oxygen_shift_and_names_it() {
    let s = set();
    let hits = spectra(&match_text(&s, &request(300.2 + OXYGEN, true, Some("analog"))).unwrap());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["score_kind"], "modified_cosine");
    assert_eq!(hits[0]["delta_formula"], "+O");
    assert!((hits[0]["delta_mz"].as_f64().unwrap() - OXYGEN).abs() < 1e-6);
    // the exact mode (and a request with no mode) finds nothing at that precursor and names nothing
    for mode in [Some("exact"), None] {
        assert!(spectra(&match_text(&s, &request(300.2 + OXYGEN, true, mode)).unwrap()).is_empty());
    }
}

#[test]
fn analog_mode_leaves_the_identity_hit_out_and_exact_names_no_shift() {
    let s = set();
    let exact = spectra(&match_text(&s, &request(300.2, false, Some("exact"))).unwrap());
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0]["score_kind"], "entropy");
    assert_eq!(exact[0]["delta_formula"], "");
    assert!(spectra(&match_text(&s, &request(300.2, false, Some("analog"))).unwrap()).is_empty());
}

#[test]
fn an_unknown_mode_is_refused() {
    let err = match_text(&set(), &request(300.2, false, Some("open"))).unwrap_err();
    assert!(err.to_json().contains("err.lib.match.request"));
}

/// `adduct`: a library that holds [M+H]+ finds the sodium ion of the same compound once the query is read as [M+Na]+; without it nothing matches.
#[cfg(feature = "flow")]
#[test]
fn a_sodium_ion_is_found_when_the_query_is_read_as_that_adduct() {
    let s = set();
    let na = 300.2 - 1.00728 + 22.98922;
    let req = |adduct: Option<&str>| {
        let mut r = json!({"prec": na, "pol": 1, "mz": MZ_B, "it": IT_B, "tol": 10, "frag_da": 0.01, "mask": 1});
        if let Some(a) = adduct {
            r["adduct"] = json!(a);
        }
        r.to_string()
    };
    assert!(spectra(&match_text(&s, &req(None)).unwrap()).is_empty());
    assert_eq!(
        spectra(&match_text(&s, &req(Some("[M+Na]+"))).unwrap()).len(),
        1
    );
    assert!(match_text(&s, &req(Some("[M-H]-"))).is_err());
}
