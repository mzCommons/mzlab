//! Synthetic restrictions exercise rule selection, not empirical specificity.
use mzlab_feat::classes::{evaluate, evaluate_with_adduct, to_json, Polarity::Pos, Table, BUNDLED};
use serde_json::json;

fn fixture() -> serde_json::Value {
    let rule = json!({"id":"pc_184","kind":"frag","formula":"C5H15NO4P","polarity":"+","role":"diagnostic","weight":3,"why":"Synthetic","adduct":"[M+H]+"});
    json!({"format":"classi-regole/2","classes":[{"id":"pc","name":"PC","rules":[rule]}]})
}

#[test]
fn restriction_requires_known_matching_adduct() {
    let t = Table::parse(&fixture().to_string()).unwrap();
    let peaks = [(t.rules[0].value, 100.)];
    let run = |a| evaluate_with_adduct(&t, &peaks, 500., Pos, 5., a);
    assert_eq!(run(Some("[M+H]+")).unwrap().classes.len(), 1);
    assert!(run(Some("[M+Na]+")).unwrap().classes.is_empty());
    assert!(evaluate(&t, &peaks, 500., Pos, 5.)
        .unwrap()
        .classes
        .is_empty());
    assert!(run(Some("[M-H]-")).is_err());
    assert!(run(Some("unknown")).is_err());
}

#[test]
fn wrong_version_polarity_or_spelling_is_rejected() {
    let mut f = fixture();
    f["format"] = json!("classi-regole/1");
    assert!(Table::parse(&f.to_string()).is_err());
    for value in [json!("[M-H]-"), json!("bad"), json!(null), json!(42)] {
        let mut f = fixture();
        f["classes"][0]["rules"][0]["adduct"] = value;
        assert!(Table::parse(&f.to_string()).is_err());
    }
}

#[test]
fn incompatible_rules_do_not_dilute_scores_or_create_ambiguity() {
    let mut f = fixture();
    let mut second = f["classes"][0].clone();
    second["id"] = json!("other");
    second["rules"][0]["id"] = json!("other-ion");
    second["rules"][0]["adduct"] = json!("[M+Na]+");
    f["classes"].as_array_mut().unwrap().push(second.clone());
    let mut support = second["rules"][0].clone();
    support["id"] = json!("support");
    support["role"] = json!("support");
    support["formula"] = json!("H2O");
    f["classes"][0]["rules"]
        .as_array_mut()
        .unwrap()
        .push(support);
    let t = Table::parse(&f.to_string()).unwrap();
    let peaks = [(t.rules[0].value, 100.)];
    let r = evaluate_with_adduct(&t, &peaks, 500., Pos, 5., Some("[M+H]+")).unwrap();
    assert_eq!(r.classes.len(), 1);
    let h = &r.classes[0];
    assert_eq!(h.score, 1.);
    assert!(h.ambiguous_with.is_empty());
    assert!(h.unmet.is_empty());
}

#[test]
fn conflicting_restrictions_cannot_hide_behind_a_valid_first_key() {
    let raw = fixture().to_string();
    let duplicate = raw.replace(
        r#""adduct":"[M+H]+""#,
        r#""adduct":"[M+H]+","adduct":"[M+Na]+""#,
    );
    assert_ne!(duplicate, raw);
    assert!(Table::parse(&duplicate).is_err());
}

#[test]
fn unrestricted_reports_are_byte_identical() {
    let t = Table::bundled().unwrap();
    let v2 = Table::parse(&BUNDLED.replace("classi-regole/1", "classi-regole/2")).unwrap();
    let peaks = [(
        t.rules.iter().find(|r| r.id == "pc_184").unwrap().value,
        100.,
    )];
    let original = evaluate(&t, &peaks, 500., Pos, 5.).unwrap();
    assert!(!original.classes.is_empty());
    // Exact synthetic classi/1 bytes from before the restriction-aware evaluator.
    assert_eq!(
        mzlab_core::budget::sha256_hex(to_json(&original).as_bytes()),
        "3f79d510f7f7e13f89416c2b7f4a9548fcdfb479c0ba32af751c827668ed5a26"
    );
    for table in [&t, &v2] {
        let report = evaluate_with_adduct(table, &peaks, 500., Pos, 5., Some("[M+Na]+")).unwrap();
        assert_eq!(to_json(&original), to_json(&report));
    }
}
