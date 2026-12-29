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

fn linked_survey() -> Value {
    let doc = ask(json!({})).unwrap();
    let w = &doc["isolation"];
    let x = &hit(&doc, "Heavy").unwrap()["library_prec"];
    json!({
        "source_id": "sample", "scan_id": "fragment", "ms1_mz": x,
        "coisolation": {
            "schema":"libmatch-coisolation/1", "provenance":"synthetic resolved survey",
            "source_id":"sample", "scan_id":"fragment", "survey_scan_id":"survey",
            "target_id":"selected", "polarity":1, "window_lo": w["lo"], "window_hi": w["hi"],
            "coverage":{"complete":true, "lo":w["lo"], "hi":w["hi"]},
            "precursors":[{"id":"selected","mz":x,"independent":true,"polarity":1}]
        }
    })
}

#[test]
fn independent_precursors_in_the_window_do_not_change_the_search() {
    let mut q = linked_survey();
    let plain = ask(json!({"ms1_mz":q["ms1_mz"]})).unwrap();
    assert!(plain.get("coisolation").is_none());
    let mut clean = ask(q.clone()).unwrap();
    let e = clean
        .as_object_mut()
        .unwrap()
        .remove("coisolation")
        .unwrap();
    assert_eq!(e["status"], "clean");
    assert_eq!(e["other_ids"], json!([]));
    assert_eq!(clean, plain);
    let s = &mut q["coisolation"];
    let mut other = s["precursors"][0].clone();
    other["id"] = "second".into();
    other["mz"] = s["window_lo"].clone();
    s["precursors"].as_array_mut().unwrap().push(other);
    for _ in 0..2 {
        let mut mixed = ask(q.clone()).unwrap();
        let e = mixed
            .as_object_mut()
            .unwrap()
            .remove("coisolation")
            .unwrap();
        assert_eq!(mixed, plain);
        assert_eq!(e["status"], "mixed");
        assert_eq!(e["other_ids"], json!(["second"]));
        for k in [
            "source_id",
            "scan_id",
            "survey_scan_id",
            "target_id",
            "provenance",
            "coverage",
        ] {
            assert_eq!(e[k], q["coisolation"][k]);
        }
        q["coisolation"]["precursors"]
            .as_array_mut()
            .unwrap()
            .reverse();
    }
}

#[test]
fn incomplete_ambiguous_and_incomparable_surveys_are_unknown() {
    let original = linked_survey();
    for (path, value) in [
        ("/source_id", json!("other")),
        ("/scan_id", json!("other")),
        ("/ms1_mz", Value::Null),
        ("/coisolation/schema", json!("future")),
        ("/coisolation/survey_scan_id", json!("fragment")),
        ("/coisolation/target_id", json!("absent")),
        ("/coisolation/provenance", json!(" ")),
        ("/coisolation/coverage/complete", json!(false)),
        ("/coisolation/coverage/lo", original["ms1_mz"].clone()),
        ("/coisolation/window_hi", original["ms1_mz"].clone()),
        ("/coisolation/polarity", json!(-1)),
        ("/coisolation/precursors/0/polarity", json!(-1)),
        ("/coisolation/precursors/0/independent", json!(false)),
        (
            "/coisolation/precursors/0/mz",
            original["coisolation"]["window_hi"].clone(),
        ),
        ("/coisolation/precursors", json!([])),
        ("/coisolation/precursors", Value::Null),
    ] {
        let mut q = original.clone();
        *q.pointer_mut(path).unwrap() = value;
        let doc = ask(q).unwrap();
        assert_eq!(doc["coisolation"]["status"], "unknown", "{path}");
        assert!(doc["coisolation"].get("other_ids").is_none());
    }
    for duplicate_id in [true, false] {
        let mut q = original.clone();
        let s = &mut q["coisolation"];
        let mut row = s["precursors"][0].clone();
        if duplicate_id {
            row["mz"] = s["window_hi"].clone();
        } else {
            row["id"] = "another".into();
        }
        s["precursors"].as_array_mut().unwrap().push(row);
        assert_eq!(ask(q).unwrap()["coisolation"]["reason"], "ambiguous");
    }
}

#[test]
fn dda_ignores_outside_precursors_and_raw_points_cannot_replace_a_survey() {
    let mut q = linked_survey();
    let x = q.as_object_mut().unwrap().remove("ms1_mz").unwrap();
    q["acquisition"] = json!("DDA");
    q["prec"] = x.clone();
    let s = &mut q["coisolation"];
    let mut outside = s["precursors"][0].clone();
    let upper = s["window_hi"].as_f64().unwrap();
    let beyond = upper + (upper - x.as_f64().unwrap());
    s["coverage"]["hi"] = json!(beyond);
    outside["mz"] = json!(beyond);
    outside["id"] = json!("outside");
    s["precursors"].as_array_mut().unwrap().push(outside);
    assert_eq!(ask(q.clone()).unwrap()["coisolation"]["status"], "clean");
    q["ms1"] = json!({"mz":[x,upper],"it":[1,1]});
    q["coisolation"]["precursors"] = json!([]);
    assert_eq!(ask(q.clone()).unwrap()["coisolation"]["status"], "unknown");
    q.as_object_mut().unwrap().remove("coisolation");
    assert!(ask(q).unwrap().get("coisolation").is_none());
}

#[test]
fn nearest_isotope_does_not_establish_survey_identity() {
    for (lo, mono) in [(368.7, false), (367.9, true)] {
        let mut q = linked_survey();
        q["prec"] = q.as_object_mut().unwrap().remove("ms1_mz").unwrap();
        q["acquisition"] = json!("DDA");
        q["charge"] = json!(1);
        q["mz"] = json!([100.1, 101.103355, 200.2, 355.3]);
        q["it"] = json!([47, 3, 40, 100]);
        q["window_lo"] = json!(lo);
        q["window_hi"] = json!(369.5);
        q["coisolation"]["window_lo"] = q["window_lo"].clone();
        q["coisolation"]["window_hi"] = q["window_hi"].clone();
        let mut base = q.clone();
        base.as_object_mut().unwrap().remove("coisolation");
        let plain = ask(base).unwrap();
        assert_eq!(plain["isotopes"]["isolated"], 1);
        assert_eq!(plain["isotopes"]["monoisotopic"], mono);
        assert!(plain["isotopes"]["joined"].as_f64().unwrap() > 0.0);
        assert!(hit(&plain, "Heavy").unwrap()["measured"].is_object());
        for mixed in [false, true] {
            if mixed {
                q["coisolation"]["precursors"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":"second","mz":369.2,"polarity":1,"independent":true}));
            }
            let mut doc = ask(q.clone()).unwrap();
            let report = doc.as_object_mut().unwrap().remove("coisolation").unwrap();
            assert_eq!(doc, plain);
            if mono {
                assert_eq!(report["status"], if mixed { "mixed" } else { "clean" });
            } else {
                assert_eq!(report["status"], "unknown");
                assert_eq!(report["reason"], "target_outside_window");
                assert!(report.get("other_ids").is_none());
            }
        }
    }
}
