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

const WIDE: &str = "id,mz,rt,datafile:A.mzML:area,lipid_annotations:lipid_annotations,lipid_annotations:ion_adduct,lipid_annotations:comment,lipid_annotations:lipid_overall_quality_score,note
1,500.1,1.0,10,PC 30:0,[M+H]+,MS1 only,0.4,x
2,600.2,2.0,20,PE 30:1,[M+H]+,,0.9,
3,700.3,3.0,30,,,,,
,800.4,4.0,40,PC 40:0,[M+Na]+,,,
";

fn folder(files: &[(&str, &[u8])]) -> Value {
    let got = run_folder(files, "positive", &build_agent("test", None)).unwrap();
    let whole = &got.files.iter().find(|x| x.0 == "import.json").unwrap().1;
    serde_json::from_slice(whole).unwrap()
}

/// How many rows a code of the loss report counts.
fn told(v: &Value, code: &str) -> u64 {
    let all = v["loss"].as_array().unwrap();
    let one = all.iter().find(|x| x["code"] == code);
    one.map_or(0, |x| x["count"].as_u64().unwrap())
}

#[test]
fn the_full_table_alone_keeps_its_lipids() {
    let v = folder(&[("wide.csv", WIDE.as_bytes())]);
    let rows = v["table"]["lipidAnnotations"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["name"], "PC 30:0");
    assert_eq!(rows[0]["method"], "lipid_annotations");
    assert_eq!(rows[0]["adduct"], "[M+H]+");
    assert_eq!(rows[0]["comment"], "MS1 only");
    assert_eq!(rows[0]["score"], "0.4");
    assert_eq!(rows[0]["file"], "wide.csv");
    assert_eq!(rows[0]["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(rows[0]["featureIndex"], 0);
    assert_eq!(rows[0]["columns"][2], "lipid_annotations:comment");
    assert_eq!(
        rows[0]["values"],
        json!(["PC 30:0", "[M+H]+", "MS1 only", "0.4"])
    );
    assert_eq!(rows[2]["row"], 4);
    assert_eq!(rows[2]["featureIndex"], Value::Null);
    assert_eq!(told(&v, "lipid_evidence"), 3);
    assert_eq!(told(&v, "columns"), 1);
    assert_eq!(told(&v, "lines"), 1);
    let features = v["table"]["features"].as_array().unwrap();
    assert!(features.iter().all(|f| f["ann"] == json!([])));
}

#[test]
fn a_lipid_in_both_files_counts_once() {
    let side = b"id,method,compound_name,adduct,score\n1,matchedlipid,PC 30:0,[M+H]+,0.40\n1,matchedlipid,PE 33:0,[M+H]+,0.2\n2,matchedlipid,PE 14:0_16:1,[M+H]+,0.9\n2,library,Other,,\n";
    let v = folder(&[("wide.csv", WIDE.as_bytes()), ("side.csv", side)]);
    let rows = v["table"]["lipidAnnotations"].as_array().unwrap();
    let names: Vec<_> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    // mzMine may write a lower level in the full table: a different name is never taken for the same lipid
    assert_eq!(
        names,
        ["PE 30:1", "PC 40:0", "PC 30:0", "PE 33:0", "PE 14:0_16:1"]
    );
    let both = &rows[2];
    assert_eq!(both["file"], "side.csv");
    assert_eq!(both["score"], "0.40");
    assert_eq!(both["comment"], "MS1 only");
    assert_eq!(both["tableRow"], 1);
    assert_eq!(both["tableValues"][3], "0.4");
    assert!(rows[3].get("comment").is_none());
    let stats = &v["table"]["stats"];
    assert_eq!(stats["lipidRowsRetained"], 5);
    assert_eq!(stats["lipidRowsInTable"], 2);
    assert_eq!(stats["lipidRowsUnlinked"], 1);
    assert_eq!(told(&v, "annotation_rows"), 1);
}
