//! Synthetic evidence is retained without proposing any identities.
use mzlab_core::flow::build_agent;
use mzlab_feat::import::{flow::run_folder, merge_annotations, table_json, Table};
use serde_json::{json, Value};

const MAIN: &[u8] = include_bytes!("../../../tests/data/untargeted/mzmine/tabella_pos.csv");
const FIRST: &[u8] = b"id,method,compound_name,adduct,score,lipid_annotation_level,extra
1,MatchedLipid,\" A, B \",raw,0.80,class,one
1,matchedlipid,,other,unknown,,two
absent,matchedlipid,Unlinked,,,species,three
absent,library,Other,,,,four
";
const SECOND: &[u8] = b"id,method,compound_name\n1,matchedlipid,Next\n";

#[test]
fn source_rows_survive_the_folder_without_becoming_identities() {
    let agent = build_agent("test", None);
    let main = ("main.csv", MAIN);
    let base = run_folder(&[main], "positive", &agent).unwrap();
    let folder = run_folder(
        &[main, ("a.csv", FIRST), ("b.csv", SECOND)],
        "positive",
        &agent,
    )
    .unwrap();
    let identities = |files: &Vec<(&str, Vec<u8>)>| {
        files
            .iter()
            .find(|x| x.0 == "import.identities.json")
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(identities(&base.files), identities(&folder.files));
    let report: Value = serde_json::from_str(&folder.report).unwrap();
    let loss = |code: &str| {
        report["loss"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["code"] == code)
    };
    assert!(loss("lipid_rows").is_none());
    assert_eq!(loss("annotation_rows").unwrap()["count"], 1);
    assert_eq!(loss("annotation_rows").unwrap()["kept"], false);
    let retained = loss("lipid_evidence").unwrap();
    assert_eq!(retained["count"], 4);
    assert_eq!(retained["kept"], true);
    let bytes = &folder
        .files
        .iter()
        .find(|x| x.0 == "import.json")
        .unwrap()
        .1;
    let v: Value = serde_json::from_slice(bytes).unwrap();
    let t = &v["table"];
    let stats = &t["stats"];
    assert_eq!(stats["annotationRows"], 5);
    assert_eq!(stats["annotationsMerged"], 0);
    assert_eq!(stats["lipidRowsDropped"], 0);
    assert_eq!(stats["lipidRowsRetained"], 4);
    assert_eq!(stats["lipidRowsUnlinked"], 1);
    let rows = t["lipidAnnotations"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["featureIndex"], rows[1]["featureIndex"]);
    assert_eq!(
        t["features"][rows[0]["featureIndex"].as_u64().unwrap() as usize]["id"],
        "1"
    );
    assert_eq!(rows[0]["name"], " A, B ");
    assert_eq!(rows[0]["adduct"], "raw");
    assert_eq!(rows[0]["score"], "0.80");
    assert_eq!(rows[0]["level"], "class");
    assert_eq!(rows[0]["row"], 1);
    assert_eq!(rows[0]["file"], "a.csv");
    assert_eq!(rows[0]["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(
        rows[0]["values"],
        json!(["1", "MatchedLipid", " A, B ", "raw", "0.80", "class", "one"])
    );
    assert_eq!(rows[1]["name"], "");
    assert_eq!(rows[1]["score"], "unknown");
    assert_eq!(rows[2]["id"], "absent");
    assert_eq!(rows[2]["featureIndex"], Value::Null);
    assert_eq!(rows[3]["file"], "b.csv");
    assert_eq!(rows[3]["row"], 1);
    assert_eq!(rows[3]["level"], "");
}

#[test]
fn repeated_ids_are_not_assigned_by_order() {
    let mut t = Table::new("mzMine", "main.csv", 1);
    for _ in 0..2 {
        t.add_feature("same", f64::default(), f64::default());
    }
    merge_annotations(
        &mut t,
        "id,method,compound_name\nsame,matchedlipid,Candidate\n",
    )
    .unwrap();
    let v: Value = serde_json::from_str(&table_json(&t)).unwrap();
    assert_eq!(v["stats"]["lipidRowsUnlinked"], 1);
    assert_eq!(v["lipidAnnotations"][0]["featureIndex"], Value::Null);
    assert!(t.features.iter().all(|f| f.ann.is_empty()));
}
