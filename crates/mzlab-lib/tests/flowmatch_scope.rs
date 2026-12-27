//! `candidates/1` keeps untouched reference metadata separate from the structural resolution supported by an achiral MS/MS match alone (`flowmatch::scope`).
//! Synthetic invented compounds only; covers stereoisomer siblings, analogues, missing/malformed keys, single-file parity, and JSON round trips.
#![cfg(feature = "flow")]

use mzlab_core::json::{parse, Value};
use mzlab_lib::flowmatch::{match_json, match_json_set};

const PARAMS: &str = r#"{"precursor_ppm":10,"tol_da":0.02,"tol_ppm":0,"top_n":10,"min_score":0,"min_shared":1,"rt_tol":0,"decoys":"none"}"#;
const ANALOG_PARAMS: &str = r#"{"exact_ppm":10,"tol_da":0.02,"tol_ppm":0,"analog_window_da":50,"analog_min_shift_da":1,"analog_prefilter":20,"top_n":10,"min_score":0,"min_shared":1,"rt_tol":0,"decoys":"none"}"#;

const KEY_R: &str = "ABCDEFGHIJKLMN-RRRRRRRRRR-N";
const KEY_S: &str = "ABCDEFGHIJKLMN-SSSSSSSSSS-N";
const KEY_CONN_ONLY: &str = "OPQRSTUVWXYZAB";
const KEY_BAD: &str = "NOT-A-KEY";

const SMILES_R: &str = "C[C@H](O)C(=O)O";
const SMILES_S: &str = "C[C@@H](O)C(=O)O";
const SMILES_CONN: &str = "CC(O)C(=O)O";

const PEAKS: [(f64, f64); 5] = [
    (61.10, 700.0),
    (73.20, 450.0),
    (85.15, 900.0),
    (99.30, 1000.0),
    (115.25, 300.0),
];

fn entry(
    name: &str,
    acc: &str,
    key: &str,
    smiles: &str,
    formula: &str,
    adduct: &str,
    prec: f64,
) -> String {
    let mut s = format!("Name: {name}\nDB#: {acc}\n");
    if !key.is_empty() {
        s += &format!("InChIKey: {key}\n");
    }
    if !smiles.is_empty() {
        s += &format!("SMILES: {smiles}\n");
    }
    if !formula.is_empty() {
        s += &format!("Formula: {formula}\n");
    }
    s += &format!(
        "Precursor_type: {adduct}\nPrecursorMZ: {prec}\nIon_mode: Positive\nNum Peaks: {}\n",
        PEAKS.len()
    );
    for (m, i) in PEAKS {
        s += &format!("{m} {i}\n");
    }
    s + "\n"
}

fn query(title: &str, prec: f64) -> String {
    let mut s = format!("BEGIN IONS\nTITLE={title}\nPEPMASS={prec}\nCHARGE=1+\nIONMODE=Positive\n");
    for (m, i) in PEAKS {
        s += &format!("{m} {i}\n");
    }
    s + "END IONS\n"
}

fn hits(text: &str) -> Vec<Value> {
    parse(text.as_bytes())
        .unwrap()
        .get("hits")
        .unwrap()
        .arr()
        .to_vec()
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::str)
}

fn bool_field(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(Value::bool)
}

fn by_name<'a>(list: &'a [Value], name: &str) -> &'a Value {
    list.iter()
        .find(|h| str_field(h, "name") == Some(name))
        .unwrap_or_else(|| panic!("missing hit {name} in {list:?}"))
}

#[test]
fn opposite_stereoisomers_keep_untouched_reference_and_unconfirmed_stereo_scope() {
    let lib = entry(
        "Ref-R", "ACC-R", KEY_R, SMILES_R, "C6H12O3", "[M+H]+", 240.15,
    ) + &entry(
        "Ref-S", "ACC-S", KEY_S, SMILES_S, "C6H12O3", "[M+H]+", 240.15,
    );
    let q = query("q_iso", 240.15);
    let out = match_json(
        "spectra.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", q.as_bytes()),
        ("lib.msp", lib.as_bytes()),
    )
    .unwrap();
    let list = hits(&out);
    assert_eq!(list.len(), 2, "{out}");

    for (name, acc, key, smiles) in [
        ("Ref-R", "ACC-R", KEY_R, SMILES_R),
        ("Ref-S", "ACC-S", KEY_S, SMILES_S),
    ] {
        let h = by_name(&list, name);
        let r = h.get("reference").expect("reference object");
        assert_eq!(str_field(r, "id"), Some(acc));
        assert_eq!(str_field(r, "name"), Some(name));
        assert_eq!(str_field(r, "inchikey"), Some(key));
        assert_eq!(str_field(r, "smiles"), Some(smiles));
        assert_eq!(str_field(r, "formula"), Some("C6H12O3"));
        assert_eq!(str_field(r, "adduct"), Some("[M+H]+"));
        assert_eq!(str_field(r, "connectivity_key"), Some("ABCDEFGHIJKLMN"));

        // Backward-compatible top-level fields mirror the untouched reference.
        assert_eq!(str_field(h, "id"), str_field(r, "id"));
        assert_eq!(str_field(h, "name"), str_field(r, "name"));
        assert_eq!(str_field(h, "inchikey"), str_field(r, "inchikey"));
        assert_eq!(str_field(h, "smiles"), str_field(r, "smiles"));

        let s = h.get("evidence_scope").expect("evidence_scope object");
        assert_eq!(str_field(s, "supported_resolution"), Some("connectivity"));
        assert_eq!(str_field(s, "stereochemistry"), Some("unconfirmed"));
        assert_eq!(str_field(s, "basis"), Some("exact_ms2"));
        assert_eq!(bool_field(s, "has_full_inchikey"), Some(true));
        assert_eq!(bool_field(s, "has_smiles"), Some(true));
    }

    // Site single-file set wrapper emits identical bytes.
    let set_out = match_json_set(
        "spectra.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", q.as_bytes()),
        &[("lib.msp", lib.as_bytes())],
    )
    .unwrap();
    assert_eq!(set_out, out);
}

#[test]
fn analogue_hit_is_scoped_as_analog_not_exact_analyte() {
    let lib = entry(
        "Parent-Ref",
        "ACC-P",
        KEY_R,
        SMILES_R,
        "C6H12O3",
        "[M+H]+",
        240.15,
    );
    let q = query("q_shift", 254.17);
    let out = match_json(
        "spectra.match",
        "modified_cosine",
        ANALOG_PARAMS,
        ("q.mgf", q.as_bytes()),
        ("lib.msp", lib.as_bytes()),
    )
    .unwrap();
    let list = hits(&out);
    assert_eq!(list.len(), 1, "{out}");

    let h = &list[0];
    let r = h.get("reference").expect("reference object");
    assert_eq!(str_field(r, "name"), Some("Parent-Ref"));
    assert_eq!(str_field(r, "inchikey"), Some(KEY_R));
    assert_eq!(str_field(r, "smiles"), Some(SMILES_R));

    let s = h.get("evidence_scope").expect("evidence_scope object");
    assert_eq!(str_field(s, "supported_resolution"), Some("analog"));
    assert_eq!(str_field(s, "stereochemistry"), Some("unconfirmed"));
    assert_eq!(str_field(s, "basis"), Some("analog_ms2"));
    assert_eq!(bool_field(s, "has_full_inchikey"), Some(true));
    assert_eq!(bool_field(s, "has_smiles"), Some(true));
}

#[test]
fn missing_connectivity_only_and_malformed_identifiers_never_upgrade_scope() {
    let lib = entry("No-Key", "ACC-0", "", "", "C6H12O3", "[M+H]+", 240.15)
        + &entry(
            "Conn-Only",
            "ACC-1",
            KEY_CONN_ONLY,
            SMILES_CONN,
            "C6H12O3",
            "[M+H]+",
            240.15,
        )
        + &entry("Bad-Key", "ACC-2", KEY_BAD, "", "C6H12O3", "[M+H]+", 240.15);
    let q = query("q_keys", 240.15);
    let out = match_json(
        "spectra.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", q.as_bytes()),
        ("lib.msp", lib.as_bytes()),
    )
    .unwrap();

    // Round-trip through serde_json preserves every reference and scope field verbatim.
    let reparsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    let round_tripped = serde_json::to_string(&reparsed).unwrap();
    let list = hits(&round_tripped);
    assert_eq!(list.len(), 3, "{out}");

    let missing = by_name(&list, "No-Key");
    let mr = missing.get("reference").unwrap();
    let ms = missing.get("evidence_scope").unwrap();
    assert_eq!(str_field(mr, "inchikey"), Some(""));
    assert_eq!(mr.get("connectivity_key"), Some(&Value::Null));
    assert_eq!(str_field(ms, "supported_resolution"), Some("candidate"));
    assert_eq!(bool_field(ms, "has_full_inchikey"), Some(false));
    assert_eq!(bool_field(ms, "has_smiles"), Some(false));

    let conn = by_name(&list, "Conn-Only");
    let cr = conn.get("reference").unwrap();
    let cs = conn.get("evidence_scope").unwrap();
    assert_eq!(str_field(cr, "inchikey"), Some(KEY_CONN_ONLY));
    assert_eq!(str_field(cr, "connectivity_key"), Some(KEY_CONN_ONLY));
    assert_eq!(str_field(cs, "supported_resolution"), Some("connectivity"));
    assert_eq!(bool_field(cs, "has_full_inchikey"), Some(false));
    assert_eq!(bool_field(cs, "has_smiles"), Some(true));

    let bad = by_name(&list, "Bad-Key");
    let br = bad.get("reference").unwrap();
    let bs = bad.get("evidence_scope").unwrap();
    assert_eq!(str_field(br, "inchikey"), Some(KEY_BAD));
    assert_eq!(br.get("connectivity_key"), Some(&Value::Null));
    assert_eq!(str_field(bs, "supported_resolution"), Some("candidate"));
    assert_eq!(bool_field(bs, "has_full_inchikey"), Some(false));
    assert_eq!(bool_field(bs, "has_smiles"), Some(false));
}

#[test]
fn dangling_hyphen_truncated_and_invalid_suffix_keys_stay_candidate_scope() {
    let cases = [
        ("Dangling", "ACC-D", "ABCDEFGHIJKLMN-"),
        ("Truncated", "ACC-T", "ABCDEFGHIJKLMN-RRRR"),
        ("BadSuffix", "ACC-X", "ABCDEFGHIJKLMN-RRRRRRRRRR-1"),
    ];
    let mut lib = String::new();
    for (name, acc, key) in cases {
        lib += &entry(name, acc, key, SMILES_CONN, "C6H12O3", "[M+H]+", 240.15);
    }
    let q = query("q_malformed", 240.15);
    let out = match_json(
        "spectra.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", q.as_bytes()),
        ("lib.msp", lib.as_bytes()),
    )
    .unwrap();
    let reparsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    let list = hits(&serde_json::to_string(&reparsed).unwrap());
    assert_eq!(list.len(), cases.len(), "{out}");
    for (name, acc, key) in cases {
        let h = by_name(&list, name);
        let r = h.get("reference").unwrap();
        let s = h.get("evidence_scope").unwrap();
        assert_eq!(str_field(r, "id"), Some(acc));
        assert_eq!(str_field(r, "inchikey"), Some(key));
        assert_eq!(r.get("connectivity_key"), Some(&Value::Null));
        assert_eq!(str_field(s, "supported_resolution"), Some("candidate"));
        assert_eq!(bool_field(s, "has_full_inchikey"), Some(false));
        assert_eq!(bool_field(s, "has_smiles"), Some(true));
    }
}
