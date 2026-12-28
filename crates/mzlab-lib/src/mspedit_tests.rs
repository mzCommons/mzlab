#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;

/// Invented records: C10H12N2O, [M+H]+ 177.10224.
const LIB: &str = "\u{feff}# a library\n\nName: Alpha\r\nPrecursorMZ: 177.1022\r\nPrecursor_type: [M+H]+\r\nIon_mode: P\r\nFormula: C10H12N2O\r\nInChIKey: AAAAAAAAAAAAAA-BBBBBBBBBB-C\r\nMy_field: kept as it is\r\nNum Peaks: 3\r\n50.5 10 \"a; b\"\r\n60.5 100\r\n70.5 40\r\n\r\nName: alpha again\nPrecursorMZ: 177.1023\nPrecursor_type: [M+H]+\nIon_mode: P\nInChIKey: AAAAAAAAAAAAAA-BBBBBBBBBB-C\nNum Peaks: 3\n50.5 11\n60.5 100\n70.5 41\n\nName: Beta\nPrecursor_type: [M+H]+\nFormula: C10H12N2O\nNum Peaks: 5\n80.5 10; 60.5 100\nName: Gamma\nPrecursorMZ: 300.5\nPrecursor_type: [M-H]-\nIon_mode: P\nFormula: C10H12N2O\nInChIKey: not a key\nNum Peaks: 0\n";

fn run(plan: &str) -> (Value, String) {
    let e = MspDoc::read("x.msp", LIB.as_bytes())
        .unwrap()
        .run(plan)
        .unwrap();
    (serde_json::from_str(&e.json).unwrap(), e.msp)
}

#[test]
fn an_empty_plan_changes_nothing_and_says_what_is_wrong() {
    let (d, msp) = run("{}");
    assert_eq!(
        (&d["records"], &d["kept"], &d["changed"]),
        (&json!(4), &json!(4), &json!(0))
    );
    let body = LIB.split_once("\n\n").unwrap().1.replace('\r', "");
    assert_eq!(
        msp.replace("\n\n", "\n").trim(),
        body.replace("\n\n", "\n").trim()
    );
    let issues = |i: usize| d["rows"][i]["issues"].clone();
    assert_eq!(issues(0), json!([]));
    assert_eq!(issues(2), json!(["precursor", "count", "order"]));
    assert_eq!(d["rows"][2]["expected"], 177.10224);
    assert_eq!(
        issues(3),
        json!(["peaks", "polarity_conflict", "precursor_off", "inchikey"])
    );
    assert_eq!(d["rows"][3]["peaks"], 0);
}

#[test]
fn the_corrections_are_written_down_and_leave_the_other_records_alone() {
    let (d, msp) = run(r#"{"fix": true}"#);
    assert_eq!(d["changed"], 1);
    let c = &d["rows"][2];
    assert_eq!(c["precursor"], 177.10224);
    assert_eq!(c["issues"], json!([]));
    let why: Vec<&str> = c["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["why"].as_str().unwrap())
        .collect();
    assert_eq!(why, ["formula", "adduct", "order", "count"]);
    assert!(msp.contains("Name: Beta\nPrecursor_type: [M+H]+\nFormula: C10H12N2O\nPrecursorMZ: 177.10224\nIon_mode: P\nNum Peaks: 2\n60.5 100\n80.5 10\n\n"), "{msp}");
    assert!(msp.contains("My_field: kept as it is\nNum Peaks: 3\n50.5 10 \"a; b\"\n"));
}

#[test]
fn a_duplicate_goes_and_the_better_record_stays() {
    let (d, msp) = run(r#"{"duplicates": true}"#);
    assert_eq!(d["removed"], json!({"duplicate": 1}));
    assert_eq!(d["rows"][1]["duplicate_of"], 1);
    assert!(d["rows"][1]["similarity"].as_f64().unwrap() > 0.99);
    assert!(!msp.contains("alpha again"));
    // another collision energy is another spectrum
    let (d, _) =
        run(r#"{"duplicates": true, "set": [{"record": 2, "field": "ce", "value": "40 eV"}]}"#);
    assert_eq!(d["removed"], json!({}));
}

#[test]
fn filters_edits_and_peak_cleaning() {
    let (d, msp) = run(
        r#"{"set": [{"record": 1, "field": "name", "value": "New\nname"}, {"record": 1, "field": "inchikey", "value": ""}], "drop": [2],
            "filter": {"min_peaks": 2, "polarity": "positive"}, "peaks": {"min_rel": 20, "max": 1}}"#,
    );
    assert_eq!(d["removed"], json!({"dropped": 1, "min_peaks": 1}));
    assert!(
        msp.starts_with("Name: New name\nPrecursorMZ: 177.1022\n"),
        "{msp}"
    );
    assert!(!msp.contains("InChIKey"));
    assert!(msp.contains("My_field: kept as it is\nNum Peaks: 1\n60.5 100\n\n"));
    assert_eq!(d["rows"][0]["changes"][0]["after"], "New\nname");
    let (d, _) = run(
        r#"{"filter": {"need": ["inchikey"], "mz": [100, 200], "adducts": ["[M+H]+"], "text": "ALPHA"}, "rows": {"show": "removed", "n": 1}}"#,
    );
    assert_eq!(d["removed"], json!({"text": 2}));
    assert_eq!(
        (d["matching"].as_u64(), d["rows"].as_array().unwrap().len()),
        (Some(2), 1)
    );
}

#[test]
fn an_annotation_stays_with_its_peak() {
    let (_, msp) = run(
        r#"{"set": [{"record": 1, "field": "rt", "value": "2.5"}], "peaks": {"max": 2}, "filter": {"text": "alpha"}}"#,
    );
    assert!(
        msp.contains("RetentionTime: 2.5\nNum Peaks: 2\n60.5 100\n70.5 40\n"),
        "{msp}"
    );
    let doc = MspDoc::read(
        "x.msp",
        b"Name: A\nPrecursorMZ: 100.5\nNum Peaks: 3\n90.5 3 \"y; z\"; 80.5 9 \"b\"\n70.5 1\n",
    )
    .unwrap();
    let msp = doc
        .run(r#"{"fix": true, "peaks": {"min_rel": 20}}"#)
        .unwrap()
        .msp;
    assert!(
        msp.ends_with("Num Peaks: 2\n80.5 9 \"b\"\n90.5 3 \"y; z\"\n\n"),
        "{msp}"
    );
}

#[test]
fn decimal_commas_are_written_as_points_everywhere() {
    let t = "Name: A\nPrecursorMZ: 200,1234\nNum Peaks: 2\n50,5 10\n60,25 100\n\nName: B\nPrecursorMZ: 210,5\nNum Peaks: 1\n50,5 10\n";
    let e = MspDoc::read("x.msp", t.as_bytes())
        .unwrap()
        .run(r#"{"fix": true}"#)
        .unwrap();
    assert!(!e.msp.contains(','), "{}", e.msp);
    assert!(e
        .msp
        .contains("PrecursorMZ: 200.1234\nNum Peaks: 2\n50.5 10\n60.25 100\n"));
}

#[test]
fn what_is_written_is_read_back_the_same() {
    let plan = r#"{"fix": true, "duplicates": true, "peaks": {"min_rel": 1}}"#;
    let (_, first) = run(plan);
    let again = MspDoc::read("x.msp", first.as_bytes())
        .unwrap()
        .run(plan)
        .unwrap();
    assert_eq!(first, again.msp);
    assert_eq!(
        serde_json::from_str::<Value>(&again.json).unwrap()["changed"],
        0
    );
}

#[test]
fn a_plan_with_a_slip_is_refused() {
    let doc = MspDoc::read("x.msp", LIB.as_bytes()).unwrap();
    let key = |p: &str| doc.run(p).err().map(|e| e.key);
    for p in [
        "[]",
        "{",
        r#"{"fixx": true}"#,
        r#"{"filter": {"minpeaks": 3}}"#,
        r#"{"fix": 1}"#,
        r#"{"filter": {"mz": [5, 1]}}"#,
        r#"{"duplicates": 2}"#,
    ] {
        assert_eq!(key(p), Some("err.msp.plan"), "{p}");
    }
    assert_eq!(key(r#"{"drop": [5]}"#), Some("err.msp.record"));
    assert_eq!(
        key(r#"{"set": [{"record": 1, "field": "colour", "value": "x"}]}"#),
        Some("err.msp.field")
    );
    let read = |n: &str, d: &[u8]| MspDoc::read(n, d).err().map(|e| e.key);
    assert_eq!(
        read("x.mgf", b"BEGIN IONS\nEND IONS\n"),
        Some("err.msp.only")
    );
    assert_eq!(read("x.msp", b"\n\n"), Some("err.msp.empty"));
}
