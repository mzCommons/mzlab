//! `frag_df` and `specific` of `libmatch/1`: a fragment every spectrum has is common, one only the hit has is rare.

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

const MZ_B: [f64; 6] = [70.1, 90.2, 110.3, 130.4, 180.5, 200.6];
const IT_B: [f64; 6] = [500.0, 200.0, 800.0, 300.0, 1000.0, 400.0];

fn spec(name: &str, prec: f64, mz: Vec<f64>) -> Spectrum {
    let it = (0..mz.len()).map(|i| 100.0 + 50.0 * i as f64).collect();
    Spectrum {
        prec,
        pol: 1,
        mz,
        it,
        meta: Meta {
            name: name.into(),
            inchikey: format!("{name:A<14}-BBBBBBBBBB-N"),
            accession: format!("ACC-{name}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    }
}

/// «Beta» plus 120 fillers that share only the peak at 70.1 with it.
fn set(fillers: usize) -> LibSet<Vec<u8>> {
    let mut v = vec![Spectrum {
        it: IT_B.to_vec(),
        ..spec("Beta", 300.2, MZ_B.to_vec())
    }];
    for i in 0..fillers {
        let u = 400.0 + i as f64;
        v.push(spec(
            &format!("F{i}"),
            500.0 + i as f64,
            vec![70.1, u, u + 0.4],
        ));
    }
    let (b, _) = build_in_memory(&v, BuildOpts::default()).unwrap();
    LibSet::new(vec![Library::open(b, CACHE_BYTES).unwrap()]).unwrap()
}

fn answer(s: &LibSet<Vec<u8>>) -> Value {
    let r = json!({"prec": 300.2, "pol": 1, "mz": MZ_B, "it": IT_B, "tol": 10, "frag_da": 0.01, "mask": 1});
    let v: Value = serde_json::from_str(&match_text(s, &r.to_string()).unwrap()).unwrap();
    v["compounds"][0]["spectra"][0].clone()
}

#[test]
fn a_fragment_in_every_spectrum_is_common_and_the_others_are_rare() {
    let hit = answer(&set(120));
    let pairs = hit["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 6);
    for p in pairs {
        let df = p["frag_df"].as_f64().unwrap();
        if (p["library_mz"].as_f64().unwrap() - 70.1).abs() < 1e-6 {
            assert!((df - 1.0).abs() < 1e-9);
        } else {
            assert!((df - 1.0 / 121.0).abs() < 1e-9, "{df}");
        }
    }
    assert_eq!(hit["specific"], 5);
}

#[test]
fn a_small_library_calls_nothing_specific_and_the_numbers_stay_shares() {
    let hit = answer(&set(3));
    assert_eq!(hit["specific"], 0);
    let df = hit["pairs"][1]["frag_df"].as_f64().unwrap();
    assert!((df - 0.25).abs() < 1e-9);
}
