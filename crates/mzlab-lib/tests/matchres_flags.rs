//! `flags` of `libmatch/1` (LIB-RED-FLAGS): the warnings under the best candidate, from the search itself and from the survey scan and the blank of the request.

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
fn the_flags_are_off_unless_asked_and_change_nothing_else() {
    let plain = ask(json!({})).unwrap();
    assert!(plain.get("flags").is_none());
    let on = ask(json!({"flags": true})).unwrap();
    assert_eq!(plain["compounds"], on["compounds"]);
    assert_eq!(on["flags"]["checked"], json!(["lead"]));
}

#[test]
fn near_equal_isomers_give_a_lead_flag_with_its_number() {
    let v = ask(json!({"flags": true})).unwrap();
    let items = v["flags"]["items"].as_array().unwrap();
    let lead = items.iter().find(|i| i["kind"] == "lead").expect("lead");
    assert!(lead["value"].as_f64().unwrap() < 0.05);
    assert_eq!(v["flags"]["inchikey14"], v["compounds"][0]["inchikey14"]);
}

#[test]
fn a_co_eluting_adduct_a_water_adduct_and_the_blank_are_named() {
    let neutral = 300.2 - 1.007276;
    let v = ask(json!({
        "flags": true,
        "ms1": {"mz": [300.2, neutral + 22.989218, 318.210565, 450.0], "it": [1000, 300, 200, 5]},
        "blank": {"mz": [300.2], "it": [100]},
    }))
    .unwrap();
    assert_eq!(
        v["flags"]["checked"],
        json!(["lead", "in_source", "adduct", "blank"])
    );
    let items = v["flags"]["items"].as_array().unwrap();
    let of = |k: &str| {
        items
            .iter()
            .find(|i| i["kind"] == k)
            .unwrap_or_else(|| panic!("{k}"))
    };
    assert_eq!(of("adduct")["label"], "[M+Na]+");
    assert_eq!(of("in_source")["label"], "H2O");
    assert!((of("blank")["value"].as_f64().unwrap() - 0.1).abs() < 1e-9);
}

#[test]
fn at_unit_resolution_only_the_lead_and_the_blank_are_checked() {
    let v = ask(json!({
        "flags": true, "tol_unit": "da", "tol": 0.5,
        "ms1": {"mz": [318.2], "it": [200]},
        "blank": {"mz": [300.2], "it": [100]},
    }))
    .unwrap();
    assert_eq!(v["hr"], false);
    assert_eq!(v["flags"]["checked"], json!(["lead", "blank"]));
}

#[test]
fn a_malformed_survey_scan_is_refused() {
    assert!(ask(json!({"flags": true, "ms1": {"mz": [1.0, 2.0], "it": [1.0]}})).is_err());
    assert!(ask(json!({"flags": true, "blank": {"mz": [1.0]}})).is_err());
}
