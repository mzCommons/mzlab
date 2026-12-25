#![cfg(feature = "attributio")]
//! Parity of the RG-xx data layer (snapshot readers, registry rules) with the golden data of the reference tool (`tools/attributio_reference.py`,
//! stage `tox-istantanee`) on the invented snapshots in `tests/data/attributio/istantanee_sintetiche/`.

#[macro_use]
mod attributio_common;
use attributio_common::*;
use mzlab_feat::attributio::tox::snapshot::*;
use mzlab_feat::attributio::tox::vocab::canon;
use serde_json::{json, Value};

fn read(name: &str) -> String {
    std::fs::read_to_string(
        root()
            .join("tests/data/attributio/istantanee_sintetiche")
            .join(name),
    )
    .expect("snapshot")
}
fn num(v: Option<f64>) -> Value {
    v.map_or(Value::Null, |x| json!(x))
}

#[test]
fn snapshots_match_the_golden_data() {
    let g = golden("tox", "istantanee.json");
    let reg = read_registry(&read("compound_registry.csv")).unwrap();
    let want = g["registry"].as_array().unwrap();
    assert_eq!(reg.len(), want.len());
    for (r, w) in reg.iter().zip(want) {
        let got = json!({
            "inchikey": r.inchikey, "inchikey_first_block": r.first_block, "canonical_name": r.canonical_name, "formula": r.formula,
            "monoisotopic_mass": num(r.monoisotopic_mass), "xlogp": num(r.xlogp), "best_level": num(r.best_level),
            "pcl_annotation_count": num(r.pcl_annotation_count), "cas": r.cas, "dtxsid": r.dtxsid,
            "ik_basis": r.ik_basis, "suspect_lists": r.suspect_lists,
        });
        for (k, v) in got.as_object().unwrap() {
            same(v, &w[k], &format!("registry {} {k}", r.first_block));
        }
    }
    let mem = read_membership(&read("reglist_membership.csv")).unwrap();
    let want = g["membership"].as_array().unwrap();
    assert_eq!(mem.len(), want.len());
    for (r, w) in mem.iter().zip(want) {
        let got = json!({
            "inchikey_skeleton": r.first_block, "list_id": r.list_id, "is_tp": r.is_tp, "lc_esi_amenable": r.lc_esi_amenable,
            "resolved_by": r.resolved_by, "list_version": r.list_version, "xlogp": r.xlogp, "cas": r.cas, "list_group": r.list_group,
        });
        for (k, v) in got.as_object().unwrap() {
            assert_eq!(v, &w[k], "membership {} {k}", r.first_block);
        }
    }
}

#[test]
fn italian_vocabulary_reads_as_english() {
    assert_eq!(canon("vero"), "true");
    assert_eq!(canon("dubbio | falso"), "doubtful | false");
    assert_eq!(canon("anything else"), "anything else");
}

// ------------------------------------------------------------------------------------------------------------------ registry rules (RG-01)
use mzlab_feat::attributio::tox::registry::*;

fn parse(v: &Value) -> Option<f64> {
    v.as_str()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|x| !x.is_nan())
}

#[test]
fn registry_rules_match_the_golden_data() {
    let g = golden("tox", "registro.json");
    let props: Vec<(i64, String)> = g["props"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.parse().unwrap(), v.as_str().unwrap().to_string()))
        .collect();
    for r in g["representative"].as_array().unwrap() {
        let got = representative_cid(r[0].as_str().unwrap(), &props, r[1].as_str());
        assert_eq!(
            got.map_or(Value::Null, |c| json!(c)),
            r[2],
            "representative {r:?}"
        );
    }
    for r in g["synonyms"].as_array().unwrap() {
        let syn: Vec<&str> = r[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        assert_eq!(json!(dtxsid_from_synonyms(&syn)), r[1], "dtxsid {syn:?}");
        assert_eq!(json!(cas_from_synonyms(&syn)), r[2], "cas {syn:?}");
    }
    for r in g["categories"].as_array().unwrap() {
        let mut counts = [None; 10];
        for (i, v) in r[0].as_array().unwrap().iter().enumerate() {
            counts[i] = v.as_f64().or_else(|| parse(v));
        }
        assert_eq!(json!(pcl_categories(&counts)), r[1], "categories {r:?}");
    }
}

// ------------------------------------------------------------------------------------------------------------------ amenability (RG-03)
use mzlab_feat::attributio::tox::amenability::lc_esi_amenable;

#[test]
fn lc_esi_amenability_matches_the_golden_data() {
    let g = golden("tox", "amenabilita.json");
    for c in g["cases"].as_array().unwrap() {
        let (verdict, rule) = lc_esi_amenable(
            c[0].as_str().unwrap_or(""),
            c[1].as_f64(),
            c[2].as_str(),
            c[3].as_i64(),
            c[4].as_f64(),
            c[5].as_str().unwrap(),
        );
        assert_eq!(
            json!([verdict, rule]),
            c[6],
            "amenability {:?}",
            &c.as_array().unwrap()[..6]
        );
    }
}
