//! `design/1`: the proposal from `samples/1`, canonical bytes for any order of the files, the findings of `validate` on five cases and the schema.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use mzlab_core::design::{self, digest, from_json, to_json, validate, Design, DesignComparison};
use mzlab_core::samples::{propose, Sample};
use serde_json::Value;

/// Files with a name, a SHA-256 made from the position, the roles `propose` guesses and the order of the run written by the user.
fn series(names: &[&str]) -> Vec<Sample> {
    let v: Vec<(String, String, String)> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.to_string(), format!("{i:02x}"), String::new()))
        .collect();
    let mut cs = propose(&v);
    for (i, c) in cs.iter_mut().enumerate() {
        c.time_confirmed = true;
        c.order = i as u32 + 1;
    }
    cs
}

fn codes(d: &Design, cs: &[Sample]) -> Vec<(String, String)> {
    validate(d, cs)
        .into_iter()
        .map(|a| (a.code.to_string(), a.series))
        .collect()
}

fn code_list(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

const FULL: [&str; 12] = [
    "QC_1",
    "ref_t005_a",
    "ref_t005_b",
    "ref_t005_c",
    "gas_t005_a",
    "gas_t005_b",
    "gas_t005_c",
    "QC_2",
    "ref_t030_a",
    "ref_t030_b",
    "ref_t030_c",
    "QC_3",
];

#[test]
fn proposal_from_the_names() {
    let cs = series(&[
        "ref_t000",
        "ref_t005_a",
        "ref_t005_b",
        "gas_t005_a",
        "gas_t005_b",
        "QC_1",
    ]);
    let d = design::propose(&cs);
    let names: Vec<&str> = d.conditions.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["ref", "gas"]);
    assert_eq!(d.reference.as_deref(), Some("ref"));
    assert_eq!(d.comparisons, [DesignComparison::VsReference]);
    assert_eq!(d.conditions[0].replicates, 2);
    assert!(d.batches.iter().all(|l| l.batch == "1") && d.batches.len() == cs.len());
    // one series without a name: one condition called ""
    let one = design::propose(&series(&["a_t5", "a_t10"]));
    assert_eq!((one.conditions.len(), one.reference.is_none()), (1, true));
}

#[test]
fn canonical_for_every_permutation_of_the_files() {
    let cs = series(&FULL);
    let want = to_json(&design::propose(&cs));
    let sha = digest(&design::propose(&cs));
    assert_eq!(sha.len(), 64);
    for k in 1..cs.len() {
        let mut p = cs.clone();
        p.rotate_left(k);
        assert_eq!(to_json(&design::propose(&p)), want, "rotation {k}");
        p.reverse();
        assert_eq!(to_json(&design::propose(&p)), want, "reversed {k}");
    }
    let back = from_json(want.as_bytes()).unwrap();
    assert_eq!(to_json(&back), want);
    assert_eq!(design::route("canonical", &want).unwrap(), want);
    assert_eq!(design::route("digest", &want).unwrap(), sha);
    assert_eq!(
        design::route("nope", "{}").unwrap_err().key,
        "error.badDesign"
    );
}

#[test]
fn five_cases_of_findings() {
    // 1: complete, nothing to say
    let cs = series(&FULL);
    let d = design::propose(&cs);
    assert_eq!(codes(&d, &cs), []);
    // 2: two replicates
    let cs2 = series(&[
        "QC_1",
        "ref_t005_a",
        "ref_t005_b",
        "gas_t005_a",
        "gas_t005_b",
        "gas_t005_c",
        "QC_2",
    ]);
    assert_eq!(
        codes(&design::propose(&cs2), &cs2),
        code_list(&[("fewReplicates", "ref")])
    );
    // 3: no QC at the end of the batch
    let cs3 = series(&[
        "QC_1",
        "ref_t005_a",
        "ref_t005_b",
        "ref_t005_c",
        "gas_t005_a",
        "gas_t005_b",
        "gas_t005_c",
    ]);
    assert_eq!(
        codes(&design::propose(&cs3), &cs3),
        code_list(&[("batchNoQc", "1")])
    );
    // 4: a second batch without QC
    let mut d4 = design::propose(&cs);
    for l in d4.batches.iter_mut().filter(|l| l.file.starts_with("gas")) {
        l.batch = "2".into();
    }
    let mut d4 = from_json(to_json(&d4).as_bytes()).unwrap();
    d4.comparisons.clear();
    assert_eq!(codes(&d4, &cs), code_list(&[("batchNoQc", "2")]));
    // 5: comparisons with an empty condition and without reference
    let mut d5 = design::propose(&cs);
    d5.comparisons = vec![DesignComparison::Pair("ref".into(), "ghost".into())];
    assert_eq!(codes(&d5, &cs), code_list(&[("emptyComparison", "ghost")]));
    d5.comparisons = vec![DesignComparison::VsReference];
    d5.reference = None;
    assert_eq!(codes(&d5, &cs), code_list(&[("refMissing", "")]));
    d5.reference = Some("ghost".into());
    assert_eq!(codes(&d5, &cs), code_list(&[("emptyComparison", "ghost")]));
}

#[test]
fn route_valida_and_schema() {
    let cs = series(&FULL);
    let d = design::propose(&cs);
    let camp = mzlab_core::samples::to_json(&cs);
    let j = to_json(&d);
    let out = design::route(
        "validate",
        &format!("{{\"samples\":{camp},\"design\":{j}}}"),
    )
    .unwrap();
    assert_eq!(out, "{\"warnings\":[],\"blocking\":false}");
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/schemi/design-1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut doc: Value = serde_json::from_str(&j).unwrap();
    doc["factors"] = serde_json::json!([{"name": "gas", "values": ["air", "N2"]}]);
    doc["conditions"][1]["levels"] = serde_json::json!({"gas": "N2"});
    assert!(fits(&doc, &schema));
    let again = from_json(doc.to_string().as_bytes()).unwrap();
    assert_eq!(again.factors[0].values, ["air", "N2"]);
    assert_eq!(
        again.conditions[1].levels,
        [("gas".to_string(), "N2".to_string())]
    );
    let mut bad = doc.clone();
    bad["comparisons"][0]["kind"] = "all".into();
    assert!(!fits(&bad, &schema));
    assert!(from_json(bad.to_string().as_bytes()).is_err());
    let mut bad = doc.clone();
    bad["schema"] = "design/2".into();
    assert!(from_json(bad.to_string().as_bytes()).is_err());
}

/// The few keywords of JSON Schema that `docs/schemi/design-1.json` uses.
fn fits(v: &Value, s: &Value) -> bool {
    let ty = |t: &str| match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ => false,
    };
    let checks = [
        s.get("type").is_none_or(|t| {
            t.as_str().map_or_else(
                || {
                    t.as_array()
                        .unwrap()
                        .iter()
                        .any(|x| ty(x.as_str().unwrap()))
                },
                ty,
            )
        }),
        s.get("const").is_none_or(|c| c == v),
        s.get("enum")
            .is_none_or(|e| e.as_array().unwrap().contains(v)),
        s.get("minimum")
            .is_none_or(|m| v.as_f64().unwrap() >= m.as_f64().unwrap()),
        s.get("required").is_none_or(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .all(|k| v.get(k.as_str().unwrap()).is_some())
        }),
        s.get("properties").is_none_or(|p| {
            p.as_object()
                .unwrap()
                .iter()
                .all(|(k, ps)| v.get(k).is_none_or(|x| fits(x, ps)))
        }),
        s.get("items")
            .is_none_or(|i| v.as_array().unwrap().iter().all(|x| fits(x, i))),
    ];
    checks.iter().all(|c| *c)
}

/// The keys of a JSON document, at any depth.
fn keys_of(v: &serde_json::Value, out: &mut std::collections::BTreeSet<String>) {
    match v {
        serde_json::Value::Object(o) => {
            for (k, x) in o {
                out.insert(k.clone());
                keys_of(x, out);
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| keys_of(x, out)),
        _ => {}
    }
}

/// A `design/1` round trip is stable and has only the keys `design-1.json` declares (the saved formats are English only); the factor levels of a
/// condition are free names and are not keys of the format.
#[test]
fn the_round_trip_has_only_the_keys_of_the_english_schema() {
    let cs = series(&["a_t5", "a_t10", "b_t5", "b_t10"]);
    let json = to_json(&design::propose(&cs));
    let back = to_json(&from_json(json.as_bytes()).unwrap());
    assert_eq!(json, back);
    assert!(json.starts_with("{\"schema\":\"design/1\","), "{json}");
    let schema: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/schemi/design-1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut declared = std::collections::BTreeSet::new();
    keys_of(&schema["properties"], &mut declared);
    declared.insert("schema".into());
    let mut got = std::collections::BTreeSet::new();
    let mut doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    for c in doc["conditions"].as_array_mut().unwrap() {
        c["levels"] = serde_json::Value::Null;
    }
    keys_of(&doc, &mut got);
    let extra: Vec<_> = got.iter().filter(|k| !declared.contains(*k)).collect();
    assert!(extra.is_empty(), "keys outside the schema: {extra:?}");
}

#[test]
fn a_reinjection_counts_as_its_sample_only_without_the_first_injection() {
    let mut cs = series(&["b_t5_a", "b_t5_b", "b_t5_c", "b_t5_d"]);
    for (c, id) in cs.iter_mut().zip(["s1", "s2", "s3", "s1"]) {
        c.sample_id = id.into();
    }
    cs[3].reinjection = true;
    let replicates = |cs: &[Sample]| design::propose(cs).conditions[0].replicates;
    assert_eq!(replicates(&cs), 3);
    // the first injection of s1 is not among the files: its re-injection stands for it
    assert_eq!(replicates(&cs[1..]), 3);
    // without a sample ID nothing says which sample it is
    cs[3].sample_id = String::new();
    assert_eq!(replicates(&cs[1..]), 2);
}

#[test]
fn an_unknown_order_does_not_say_that_the_qc_are_not_at_the_ends() {
    let unknown = |names: &[&str]| {
        let mut cs = series(names);
        cs.iter_mut().for_each(|c| c.order = 0);
        cs
    };
    // by name the QC files are together: nobody knows where they were in the run
    let cs = unknown(&FULL);
    assert_eq!(codes(&design::propose(&cs), &cs), []);
    // a batch with no QC lacks them in any order
    let cs = unknown(&["ref_t005_a", "ref_t005_b", "ref_t005_c"]);
    assert_eq!(
        codes(&design::propose(&cs), &cs),
        code_list(&[("batchNoQc", "1")])
    );
}
