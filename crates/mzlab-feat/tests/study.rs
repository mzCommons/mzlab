//! `study/1`: the join audit on invented tables (tests/data/study); the route of the site and the app.

use mzlab_feat::study::{open, route, SHEET};

const MET: &[u8] = include_bytes!("../../../tests/data/study/metabolites.csv");
const PROT: &[u8] = include_bytes!("../../../tests/data/study/proteins.tsv");
const SAMPLES: &[u8] = include_bytes!("../../../tests/data/study/samples.csv");

fn files() -> [(&'static str, &'static [u8]); 2] {
    [("metabolites.csv", MET), ("proteins.tsv", PROT)]
}

fn value(doc: &[u8]) -> serde_json::Value {
    serde_json::from_slice(doc).unwrap()
}

#[test]
fn the_audit_says_what_is_missing() {
    let j = open(&files(), SAMPLES).unwrap();
    let doc = value(j.json().as_bytes());
    assert_eq!(doc["samples"], 24);
    assert_eq!(doc["samples_in_every_table"], 23);
    assert_eq!(doc["samples_missing_a_table"][0]["sample_id"], "S23");
    let met = &doc["tables"][0];
    assert_eq!(
        (&met["missing"], &met["zeros"], &met["unreadable"]),
        (&3.into(), &1.into(), &1.into())
    );
    assert_eq!(met["batch_group_confounding"], "none");
    assert_eq!(doc["tables"][1]["format"], "long");
    let csv = j.csv();
    assert!(csv.contains("S00,P00,ctl,,proteins.tsv,b1,p_planted,,"));
    assert!(csv.contains(",counts*s,level=2a,1\n"));
}

#[test]
fn ids_are_never_guessed_and_conflicts_are_left_out() {
    let sheet = "layer,column,sample_id,subject_id,group\n\
        a.csv,c1,S1,P1,ctl\na.csv,c2,S2,P2,ctl\na.csv,c3,S3,P3,ctl\nb.csv,c1,s-1,P1,ctl\nb.csv,c2,S2,P9,ctl\nb.csv,c4,S3,P3,ctl\n";
    let a: &[u8] = b"id;c1;c2;c3\nx;1;2;3\n";
    let j = open(
        &[("a.csv", a), ("b.csv", b"id,c1,c2,extra\ny,1,2,3\n")],
        sheet.as_bytes(),
    )
    .unwrap();
    let doc = value(j.json().as_bytes());
    assert_eq!(doc["near_ids"][0], serde_json::json!(["S1", "s-1"]));
    assert_eq!(
        doc["conflicts"][0],
        serde_json::json!({"sample_id": "S2", "field": "subject_id"})
    );
    assert_eq!(doc["tables"][1]["columns_absent"][0], "c4");
    assert_eq!(doc["tables"][1]["columns_not_used"][0], "extra");
    assert_eq!(doc["samples_in_every_table"], 0);
}

#[test]
fn batch_that_follows_group_is_called_confounded() {
    let sheet = "layer,column,sample_id,group,batch\na.csv,c1,S1,ctl,1\na.csv,c2,S2,ctl,1\na.csv,c3,S3,trt,2\na.csv,c4,S4,trt,2\n";
    let j = open(
        &[("a.csv", b"id,c1,c2,c3,c4\nx,1,2,3,4\n")],
        sheet.as_bytes(),
    )
    .unwrap();
    let doc = value(j.json().as_bytes());
    assert_eq!(doc["tables"][0]["batch_group_confounding"], "complete");
    assert_eq!(doc["tables"][0]["cramers_v"], 1.0);
}

#[test]
fn the_route_is_the_engine_and_wrong_input_is_named() {
    let all: Vec<(&str, &[u8])> = vec![files()[0], files()[1], (SHEET, SAMPLES)];
    let j = open(&files(), SAMPLES).unwrap();
    assert_eq!(route("join", &all).unwrap(), j.json().into_bytes());
    assert_eq!(route("join.csv", &all).unwrap(), j.csv().into_bytes());
    let sheet = String::from_utf8(route("sheet", &files()).unwrap()).unwrap();
    assert!(sheet.starts_with("layer,column,sample_id,"));
    assert!(sheet.contains("metabolites.csv,S00,,") && sheet.contains("proteins.tsv,S00-p,,"));
    assert!(!sheet.contains(",level,"));
    let key = |r: mzlab_core::error::Result<Vec<u8>>| r.unwrap_err().key;
    assert_eq!(key(route("join", &files())), "err.study.sheet");
    assert_eq!(key(route("links", &all)), "err.study.input");
    assert_eq!(
        key(route("join", &[("other.csv", MET), (SHEET, SAMPLES)])),
        "err.study.layer"
    );
}
