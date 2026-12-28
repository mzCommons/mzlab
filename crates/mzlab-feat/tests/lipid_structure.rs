//! Synthetic shorthand panel v2. Expectations are transcribed independently of the parser.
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
        assert_eq!(row["structureFormat"], "lipid-structure/2");
        assert!(row["featureIndex"].is_null());
    }
    rows.clone()
}

#[test]
fn shorthand_v2() {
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

/// (reported name, reported level, structure level, standard name). A null name means none can be written honestly.
const NAMES: [(&str, &str, &str, Option<&str>); 46] = [
    ("PC", "", "class", Some("PC")),
    ("PC 16:0/18:1(9Z)", "class", "class", Some("PC")),
    (
        "PC 16:0/18:1(9Z)",
        "species_level",
        "species",
        Some("PC 34:1"),
    ),
    (
        "PC 16:0/18:1(9Z)",
        "molec_species_level",
        "molecular",
        Some("PC 16:0_18:1"),
    ),
    (
        "PC 16:0/18:1(9Z)",
        "Molecular species level",
        "molecular",
        Some("PC 16:0_18:1"),
    ),
    (
        "PC 16:0/18:1(9Z)",
        "sn-position level",
        "sn",
        Some("PC 16:0/18:1"),
    ),
    ("PC 16:0/18:1(9Z)", "", "sn", Some("PC 16:0/18:1(9Z)")),
    ("PC 18:1/16:0", "", "sn", Some("PC 18:1/16:0")),
    ("PC 18:1_16:0", "", "molecular", Some("PC 16:0_18:1")),
    (
        "TG 18:2_18:1_16:0",
        "",
        "molecular",
        Some("TG 16:0_18:1_18:2"),
    ),
    // Ethers. A species name cannot hold the vinyl bond, a proven one can.
    ("PC 18:1_O-16:0", "", "molecular", Some("PC O-16:0_18:1")),
    ("PC O-16:0/18:1", "species", "species", Some("PC O-34:1")),
    ("PC O-16:0_O-18:1", "species", "species", Some("PC dO-34:1")),
    ("PC dO-34:1", "", "species", Some("PC dO-34:1")),
    ("PE P-16:0_18:1", "", "molecular", Some("PE P-16:0_18:1")),
    (
        "PE P-16:0_18:1",
        "species_level",
        "species",
        Some("PE O-34:2"),
    ),
    ("PE P-34:1", "", "species", Some("PE P-34:1")),
    ("PE P-34:1", "species_level", "species", Some("PE O-34:2")),
    ("LPE P-16:0", "species_level", "species", Some("LPE O-16:1")),
    // Vacant positions make the order of the others known.
    ("LPC 16:0/0:0", "", "sn", Some("LPC 16:0/0:0")),
    ("LPC 0:0/16:0", "", "sn", Some("LPC 0:0/16:0")),
    (
        "LPC 0:0/16:0",
        "molec_species_level",
        "molecular",
        Some("LPC 16:0"),
    ),
    ("MG 0:0/18:0/0:0", "", "sn", Some("MG 0:0/18:0/0:0")),
    ("DG 18:1/16:0/0:0", "", "sn", Some("DG 18:1/16:0/0:0")),
    (
        "DG 18:1/16:0/0:0",
        "molecular",
        "molecular",
        Some("DG 16:0_18:1"),
    ),
    ("DG 18:1/16:0", "", "molecular", Some("DG 16:0_18:1")),
    (
        "BMP 16:0/0:0/18:1/0:0",
        "",
        "sn",
        Some("BMP 16:0/0:0/18:1/0:0"),
    ),
    (
        "LCL 18:1/18:2/18:2/0:0",
        "",
        "sn",
        Some("LCL 18:1/18:2/18:2/0:0"),
    ),
    (
        "CL 18:2_18:1_18:2_18:2",
        "",
        "molecular",
        Some("CL 18:1_18:2_18:2_18:2"),
    ),
    (
        "CL 18:1/18:2/18:2/18:2",
        "species",
        "species",
        Some("CL 72:7"),
    ),
    // Sphingoid bases: the old letters and the oxygen counts are one notation.
    ("Cer d18:1/16:0", "", "molecular", Some("Cer 18:1;O2/16:0")),
    (
        "Cer 18:1;2O/16:0",
        "",
        "molecular",
        Some("Cer 18:1;O2/16:0"),
    ),
    (
        "Cer t18:0/24:0;O",
        "",
        "molecular",
        Some("Cer 18:0;O3/24:0;O"),
    ),
    (
        "Cer t18:0/24:0;O",
        "species",
        "species",
        Some("Cer 42:0;O4"),
    ),
    ("Cer m18:1/16:0", "species", "species", Some("Cer 34:1;O")),
    ("SM d34:1", "", "species", Some("SM 34:1;O2")),
    (
        "SM 18:1(4E);O2/16:0",
        "molec_species_level",
        "molecular",
        Some("SM 18:1;O2/16:0"),
    ),
    (
        "Hex2Cer 18:1;O2/16:0",
        "",
        "molecular",
        Some("Hex2Cer 18:1;O2/16:0"),
    ),
    ("SPB 18:1;O2", "", "molecular", Some("SPB 18:1;O2")),
    ("Cer 18:1/16:0", "", "molecular", None),
    ("Cer 34:1", "", "species", None),
    // Oxidised chains.
    ("FA 18:1;O", "", "molecular", Some("FA 18:1;O")),
    ("PC 16:0_20:4;2O", "species", "species", Some("PC 36:4;O2")),
    ("CAR 18:1(9Z)", "species", "species", Some("CAR 18:1")),
    ("CE 18:2", "", "molecular", Some("CE 18:2")),
    ("PC 34:1 | PE 34:1", "", "ambiguous", None),
];

#[test]
fn the_standard_name_stops_at_the_supported_level() {
    let rows = panel(&NAMES.map(|n| (n.0, n.1)));
    for (r, (name, level, structure, shorthand)) in rows.iter().zip(NAMES) {
        assert_eq!(r["structureLevel"], structure, "{name} at {level:?}");
        assert_eq!(r["shorthand"].as_str(), shorthand, "{name} at {level:?}");
    }
}

/// A standard name read again gives itself and the same structure.
#[test]
fn the_standard_name_round_trips() {
    let named = NAMES.map(|n| (n.3.unwrap_or("PC"), ""));
    let (first, again) = (panel(&NAMES.map(|n| (n.0, n.1))), panel(&named));
    for ((a, b), n) in first.iter().zip(&again).zip(NAMES) {
        let Some(name) = n.3 else { continue };
        assert_eq!(b["shorthand"], name);
        for key in ["lipidClass", "totalCarbons", "totalDoubleBonds"] {
            assert_eq!(a[key], b[key], "{key} of {name}");
        }
        // One chain is its own sum: the text cannot say which of the two was meant.
        if a["structureLevel"] != "species" || b["chainOrder"] != "single" {
            for key in ["structureLevel", "chainOrder"] {
                assert_eq!(a[key], b[key], "{key} of {name}");
            }
        }
    }
}

#[test]
fn vacant_positions_and_ethers_keep_their_place() {
    let r = panel(&[
        ("LPC 0:0/16:0", ""),
        ("DG O-16:0/18:1(9Z)/0:0", ""),
        ("DG O-16:0/18:1(9Z)/0:0", "molecular"),
        ("PE P-16:0/18:1", "species"),
    ]);
    assert_eq!(r[0]["chains"], json!(["0:0", "16:0"]));
    assert_eq!(r[0]["linkages"], json!(["vacant", "acyl"]));
    assert_eq!(r[1]["linkages"], json!(["O-", "acyl", "vacant"]));
    assert_eq!(r[1]["bondPositions"], json!(["", "9Z", ""]));
    assert_eq!(r[2]["chains"], json!(["O-16:0", "18:1"]));
    assert_eq!(r[3]["linkages"], json!(["O-"]));
    assert_eq!(r[3]["totalDoubleBonds"], 2);
}

#[test]
fn unsupported_precision_has_no_standard_name() {
    for r in panel(
        &[
            "LPC 0:0/0:0",
            "LPC 16:0/18:1",
            "LPC 16:0_0:0",
            "PC 0:0/16:0",
            "DG 16:0/18:1/18:1",
            "TG 16:0_36:2",
            "PC tO-34:1",
            "PC dO-16:0_18:1",
            "FA O-16:0",
            "FA 18:1;OH",
            "FA 18:1;O1",
            "FA 18:1;O0",
            "Cer 18:1;1OH,3OH/16:0",
            "SM[D9] 34:1;O2",
            "PIP2 38:4",
        ]
        .map(|n| (n, "")),
    ) {
        assert_eq!(r["structureLevel"], "unsupported", "{}", r["name"]);
        assert!(r["shorthand"].is_null() && r["totalCarbons"].is_null());
    }
}
