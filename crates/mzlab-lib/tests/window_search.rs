//! A search over a DIA isolation window: every candidate is compared with the fragments below its own precursor, and the window centre is no mass.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

fn set() -> LibSet<Vec<u8>> {
    let entry = |name: &str, prec: f64, mz: &[f64], it: &[f64]| Spectrum {
        prec,
        pol: 1,
        mz: mz.to_vec(),
        it: it.to_vec(),
        meta: Meta {
            name: name.into(),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        ..Spectrum::default()
    };
    let list = [
        entry("Heavy", 368.0, &[100.1, 200.2, 355.3], &[50.0, 40.0, 100.0]),
        entry("Light", 335.0, &[100.1, 200.2], &[50.0, 40.0]),
        entry(
            "Outside",
            371.0,
            &[100.1, 200.2, 355.3],
            &[50.0, 40.0, 100.0],
        ),
    ];
    let (b, _) = build_in_memory(&list, BuildOpts::default()).unwrap();
    LibSet::new(vec![Library::open(b, CACHE_BYTES).unwrap()]).unwrap()
}

fn ask(extra: Value) -> Result<Value, String> {
    let mut req = json!({"prec": 341.0, "pol": 1, "mz": [100.1, 200.2, 355.3], "it": [50, 40, 100],
        "acquisition": "DIA", "window_lo": 330, "window_hi": 370, "mask": 1});
    for (k, v) in extra.as_object().unwrap() {
        req[k] = v.clone();
    }
    match_text(&set(), &req.to_string())
        .map(|t| serde_json::from_str(&t).unwrap())
        .map_err(|e| e.to_json())
}

fn hit<'a>(doc: &'a Value, name: &str) -> Option<&'a Value> {
    let all = doc["compounds"].as_array().unwrap();
    all.iter()
        .find(|c| c["name"] == name)
        .map(|c| &c["spectra"][0])
}

#[test]
fn a_candidate_keeps_its_fragments_above_the_centre_and_no_mass_error() {
    let doc = ask(json!({})).unwrap();
    // the peak at 355.3 is above the centre: a fragment of the heavy entry, never one of the light entry
    for (name, of) in [("Heavy", 3), ("Light", 2)] {
        let h = hit(&doc, name).unwrap();
        assert!(h["score"].as_f64().unwrap() > 0.9999, "{name}: {h}");
        assert_eq!(
            (h["matched"].as_i64(), h["of"].as_i64()),
            (Some(of), Some(of)),
            "{name}"
        );
        assert!(h["delta_ppm"].is_null() && h["delta_mz"].is_null(), "{h}");
    }
    assert!(hit(&doc, "Outside").is_none());
    assert_eq!(doc["isolation"]["search_mz"], 350.0);
}

#[test]
fn a_strong_peak_above_a_candidate_does_not_hide_its_weak_fragments() {
    // 1 and 0.8 are under 1 % of the peak at 355.3, which cannot come from the light entry
    let doc = ask(json!({"it": [1, 0.8, 500]})).unwrap();
    let h = hit(&doc, "Light").unwrap();
    assert!(h["score"].as_f64().unwrap() > 0.9999, "{h}");
    assert_eq!(h["pairs"][1]["query_mz"], 200.2);
    assert_eq!(hit(&doc, "Heavy").unwrap()["of"], 1);
}

#[test]
fn a_chosen_ion_has_a_mass_error_and_the_window_refuses_what_needs_one() {
    let doc = ask(json!({"ms1_mz": 368.0})).unwrap();
    assert!(hit(&doc, "Light").is_none());
    assert_eq!(hit(&doc, "Heavy").unwrap()["delta_mz"], 0.0);
    assert!(ask(json!({"mode": "analog"})).unwrap_err().contains("mode"));
    let analogs = ask(json!({"analogs": true})).unwrap();
    assert_eq!(analogs["compounds"].as_array().unwrap().len(), 2);
}
