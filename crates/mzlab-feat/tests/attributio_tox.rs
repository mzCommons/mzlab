#![cfg(feature = "attributio")]
//! Parity of the RG-xx data layer (snapshot readers) with the golden data of the reference tool (`tools/attributio_reference.py`,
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
