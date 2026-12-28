//! Synthetic shorthand panel v1. Expectations are transcribed independently of the parser.
use mzlab_core::flow::build_agent;
use mzlab_feat::import::flow::run_folder;
use serde_json::{json, Value};

fn panel(cases: &[(&str, &str)]) -> Vec<Value> {
    let main = include_bytes!("../../../tests/data/untargeted/mzmine/tabella_pos.csv");
    let mut csv = String::from("id,method,compound_name,lipid_annotation_level\n");
    for (name, level) in cases {
        csv.push_str(&format!("absent,matchedlipid,\"{name}\",{level}\n"));
    }
    let folder = run_folder(
        &[("main.csv", main.as_slice()), ("a.csv", csv.as_bytes())],
        "positive",
        &build_agent("test", None),
    )
    .unwrap();
    let bytes = &folder
        .files
        .iter()
        .find(|x| x.0 == "import.json")
        .unwrap()
        .1;
    let v: Value = serde_json::from_slice(bytes).unwrap();
    let rows = v["table"]["lipidAnnotations"].as_array().unwrap();
    assert_eq!(rows.len(), cases.len());
    for (row, (name, level)) in rows.iter().zip(cases) {
        assert_eq!(row["name"], *name);
        assert_eq!(row["values"][2], *name);
        assert_eq!(row["level"], *level);
        assert_eq!(row["structureFormat"], "lipid-structure/1");
        assert!(row["featureIndex"].is_null());
    }
    rows.clone()
}

#[test]
fn shorthand_v1() {
    let rows = panel(&[
        (" PC O-34:1 ", ""),
        ("PE P-16:0_18:1", ""),
        ("PC 16:0/18:2(9Z,12Z)", ""),
        ("Cer d18:1/16:0", ""),
        ("SM 18:1;O2/16:0", ""),
        ("HexCer 34:1;O2", ""),
        ("TG 16:0_18:1_18:2", ""),
        ("FA 18:1", ""),
        ("PC", ""),
    ]);
    for (r, (class, c, b, order)) in rows.iter().zip([
        ("PC", 34, 1, "unknown"),
        ("PE", 34, 1, "unknown"),
        ("PC", 34, 2, "sn"),
        ("Cer", 34, 1, "roles"),
        ("SM", 34, 1, "roles"),
        ("HexCer", 34, 1, "unknown"),
        ("TG", 52, 3, "unknown"),
        ("FA", 18, 1, "single"),
    ]) {
        assert_eq!(r["lipidClass"], class);
        assert_eq!(r["totalCarbons"], c);
        assert_eq!(r["totalDoubleBonds"], b);
        assert_eq!(r["chainOrder"], order);
    }
    assert_eq!(rows[0]["linkages"], json!(["O-"]));
    assert_eq!(rows[0]["chains"], json!([]));
    assert_eq!(rows[1]["linkages"], json!(["P-", "acyl"]));
    assert_eq!(rows[2]["chains"], json!(["16:0", "18:2(9Z,12Z)"]));
    assert_eq!(rows[2]["bondPositions"], json!(["", "9Z,12Z"]));
    assert_eq!(rows[3]["linkages"], json!(["base", "amide"]));
    assert_eq!(rows[8]["structureLevel"], "class");
}

#[test]
fn source_caps_and_ambiguity() {
    let r = panel(&[
        ("PC 16:0/18:1(9Z)", "MOLECULAR_SPECIES"),
        ("PC 16:0/18:1", "species"),
        ("PC 34:1", "class"),
        ("PC 34:1 | PE 34:1", ""),
        ("PC 16:0_18:1", ""),
        ("PC 34:1", "sn"),
        ("PC 34:1", "unrecognized"),
    ]);
    assert_eq!(r[0]["chainOrder"], "unknown");
    assert_eq!(r[0]["chains"], json!(["16:0", "18:1"]));
    assert_eq!(r[0]["bondPositions"], json!(["", ""]));
    assert_eq!(r[1]["structureLevel"], "species");
    assert_eq!(r[1]["chains"], json!([]));
    assert_eq!(r[2]["structureLevel"], "class");
    assert!(r[2]["totalCarbons"].is_null());
    assert_eq!(r[3]["structureLevel"], "ambiguous");
    assert_eq!(r[3]["lipidClass"], Value::Null);
    assert_eq!(r[4]["structureLevel"], "molecular");
    assert_eq!(r[5]["structureLevel"], "species");
    assert_eq!(r[6]["structureLevel"], "unsupported");
}

#[test]
fn no_partial_parse_or_invented_positions() {
    for r in panel(
        &[
            "",
            "PC 34:1(9Z)",
            "PC 16:0/18:2(9Z)",
            "PC 16:0/18:2(9Z,9E)",
            "FA 18:1(18)",
            "FA 18:1(17Z)",
            "PE P-16:1(1Z)_18:0",
            "FA 18:1(0Z)",
            "TG 16:0_18:1/18:1",
            "PC 16:0/18:1/20:0",
            "Cer 16:0_d18:1",
            "PC d18:1/16:0",
            "PC 0:0/16:0",
            "FA 99999999999:0",
            "FA 1:2",
            "FA 18:1(9X)",
            "PC 18:1/16:0 extra",
            "PC 16:0/?",
            "FA 16:0(1)",
        ]
        .map(|n| (n, "")),
    ) {
        assert!(matches!(
            r["structureLevel"].as_str(),
            Some("unsupported" | "ambiguous")
        ));
        assert!(r["totalCarbons"].is_null());
        assert_eq!(r["chains"], json!([]));
    }
}

#[test]
fn molecular_ceiling_removes_only_locants_from_oxygenated_bases() {
    let rows = panel(&[
        ("SM 18:1(4E);O2/16:0", "MOLECULAR_SPECIES"),
        ("SM 18:1(4E);O3/16:0", "MOLECULAR_SPECIES"),
        ("SM 18:1;O2/16:0", "MOLECULAR_SPECIES"),
        ("SM 18:1(4E);O3/16:0", ""),
    ]);
    for (row, base) in rows.iter().zip(["18:1;O2", "18:1;O3", "18:1;O2"]) {
        assert_eq!(row["chains"], json!([base, "16:0"]));
        assert_eq!(row["bondPositions"], json!(["", ""]));
    }
    assert_eq!(rows[3]["chains"], json!(["18:1(4E);O3", "16:0"]));
    assert_eq!(rows[3]["bondPositions"], json!(["4E", ""]));
}
