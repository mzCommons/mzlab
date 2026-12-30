//! `study/1`: the join audit and the associations on invented tables (tests/data/study); the route of the site and the app.

use mzlab_feat::study::{links, open, route, LinkOpts, SHEET};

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

fn pairs(adjust: &str) -> (Vec<(String, String)>, serde_json::Value) {
    let j = open(&files(), SAMPLES).unwrap();
    let found = links(&j, &LinkOpts::parse(adjust).unwrap()).unwrap();
    let doc = value(found.json(&j).as_bytes());
    let listed = doc["associations"]["listed"].as_array().unwrap();
    let hits = listed
        .iter()
        .filter(|l| l["q"].as_f64().unwrap() <= 0.05)
        .map(|l| {
            (
                l["feature_a"].as_str().unwrap().into(),
                l["feature_b"].as_str().unwrap().into(),
            )
        })
        .collect();
    (hits, doc)
}

#[test]
fn the_planted_pair_stays_and_the_batch_pair_goes_when_batch_is_removed() {
    let (plain, _) = pairs("adjust=none");
    assert!(
        plain.contains(&("m_batch".into(), "p_batch".into())),
        "{plain:?}"
    );
    let (hits, doc) = pairs("adjust=batch");
    assert_eq!(hits, [("m_planted".to_string(), "p_planted".to_string())]);
    let a = &doc["associations"];
    assert_eq!(a["tests"], 25);
    assert_eq!(a["shuffled_found"].as_array().unwrap().len(), 20);
    assert!(
        a["shuffled_found"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n.as_u64() > Some(0))
            .count()
            <= 4
    );
    assert_eq!(a["samples_a_shuffle_can_move"], 23);
    // paired: each subject's mean is removed, so only the changes within a subject are compared
    let (_, doc) = pairs("adjust=batch,subject");
    assert!(doc["associations"]["listed"][0]["n"].as_u64().unwrap() <= 23);
}

#[test]
fn the_route_is_the_engine_and_wrong_input_is_named() {
    let all: Vec<(&str, &[u8])> = vec![files()[0], files()[1], (SHEET, SAMPLES)];
    let j = open(&files(), SAMPLES).unwrap();
    assert_eq!(route("join", "", &all).unwrap(), j.json().into_bytes());
    assert_eq!(route("join.csv", "", &all).unwrap(), j.csv().into_bytes());
    assert_eq!(
        route("links.csv", "adjust=batch", &all).unwrap(),
        links(&j, &LinkOpts::default())
            .unwrap()
            .csv(&j)
            .into_bytes()
    );
    let sheet = String::from_utf8(route("sheet", "", &files()).unwrap()).unwrap();
    assert!(sheet.starts_with("layer,column,sample_id,"));
    assert!(sheet.contains("metabolites.csv,S00,,") && sheet.contains("proteins.tsv,S00-p,,"));
    assert!(!sheet.contains(",level,"));
    let key = |r: mzlab_core::error::Result<Vec<u8>>| r.unwrap_err().key;
    assert_eq!(key(route("join", "", &files())), "err.study.sheet");
    assert_eq!(key(route("links", "alpha=2", &all)), "err.study.input");
    assert_eq!(
        key(route("join", "", &[("other.csv", MET), (SHEET, SAMPLES)])),
        "err.study.layer"
    );
}

#[test]
fn every_list_of_pairs_says_the_external_check_failed() {
    let (_, doc) = pairs("adjust=batch");
    assert_eq!(
        doc["associations"]["external_validation"]["status"],
        "not_passed"
    );
    let j = open(&files(), SAMPLES).unwrap();
    let csv = links(&j, &LinkOpts::default()).unwrap().csv(&j);
    assert!(csv
        .lines()
        .next()
        .unwrap()
        .ends_with(",external_validation"));
    assert!(csv.lines().skip(1).all(|l| l.ends_with(",not_passed")));
}
