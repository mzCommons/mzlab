//! `compare` of `libmatch/1` (LIB-ISOMER-COMPARE): two isomers of near-equal score, and the peaks that tell them apart.

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

fn spec(name: &str, mz: Vec<f64>) -> Spectrum {
    let it = (0..mz.len()).map(|i| 100.0 + 50.0 * i as f64).collect();
    Spectrum {
        prec: 300.2,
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
    }
}

fn set() -> LibSet<Vec<u8>> {
    let v = vec![
        spec("IsoA", vec![70.1, 110.3, 130.4, 150.5, 200.6]),
        spec("IsoB", vec![70.1, 110.3, 130.4, 180.5, 240.7]),
    ];
    let (b, _) = build_in_memory(&v, BuildOpts::default()).unwrap();
    LibSet::new(vec![Library::open(b, CACHE_BYTES).unwrap()]).unwrap()
}

fn ask(extra: Value) -> Result<Value, String> {
    let mut r = json!({"prec": 300.2, "pol": 1, "mz": [70.1, 110.3, 130.4, 150.5, 180.5], "it": [300, 800, 500, 400, 600], "tol": 10, "frag_da": 0.01, "mask": 1});
    r.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    match_text(&set(), &r.to_string())
        .map(|t| serde_json::from_str(&t).unwrap())
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn each_isomer_gets_its_own_peaks_and_the_strong_ones_the_query_lacks() {
    let v = ask(json!({"compare": ["ISOAAAAAAAAAAA", "ISOBAAAAAAAAAA"]})).unwrap();
    let c = v["compare"]["candidates"].as_array().unwrap();
    assert_eq!(c[0]["only"], json!([150.5]));
    assert_eq!(c[0]["absent_mz"], json!([200.6]));
    assert_eq!(c[1]["only"], json!([180.5]));
    assert_eq!(c[1]["absent_mz"], json!([240.7]));
}

#[test]
fn the_text_form_gives_the_same_answer_and_nothing_else_changes() {
    let a = ask(json!({"compare": "ISOAAAAAAAAAAA, ISOBAAAAAAAAAA"})).unwrap();
    let b = ask(json!({"compare": ["ISOAAAAAAAAAAA", "ISOBAAAAAAAAAA"]})).unwrap();
    assert_eq!(a, b);
    let plain = ask(json!({})).unwrap();
    assert!(plain.get("compare").is_none());
    assert_eq!(plain["compounds"], a["compounds"]);
}

#[test]
fn an_unknown_key_or_a_wrong_count_is_refused() {
    assert!(ask(json!({"compare": ["ISOAAAAAAAAAAA", "NONEAAAAAAAAAA"]})).is_err());
    assert!(ask(json!({"compare": ["ISOAAAAAAAAAAA"]})).is_err());
}
