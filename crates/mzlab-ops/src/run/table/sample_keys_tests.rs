use super::ordered;
use mzlab_core::json::{parse, Value};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

fn meta(first: &str, original: &str) -> Value {
    let text = format!(
        r#"{{"files":2,"inputs":[
            {{"name":"alpha.mzML","sha256":"{first}","original":"{original}"}},
            {{"name":"beta.mzML","sha256":"{B}"}}
        ]}}"#
    );
    parse(text.as_bytes()).unwrap()
}

fn samples(first: &str, second: &str) -> String {
    format!(
        r#"{{"schema":"samples/1","samples":[
            {{"file":"alpha.mzML","sha256":"{first}"}},
            {{"file":"beta.mzML","sha256":"{second}"}}
        ]}}"#
    )
}

fn assert_reversed(text: &str, table: &Value) {
    let output = ordered(text, table).unwrap();
    let before = parse(text.as_bytes()).unwrap();
    let after = parse(output.as_bytes()).unwrap();
    let rows = before.get("samples").unwrap().arr();
    assert_eq!(
        after.get("samples").unwrap().arr(),
        &[rows[1].clone(), rows[0].clone()]
    );
}

#[test]
fn digest_follows_renamed_files_even_when_names_are_swapped() {
    assert_reversed(&samples(B, A), &meta(A, ""));
}

#[test]
fn centroided_input_matches_original_digest() {
    assert_reversed(&samples(B, A), &meta(C, A));
}

#[test]
fn duplicate_digests_are_ambiguous_even_with_distinct_names() {
    assert!(ordered(&samples(B, B), &meta(B, "")).is_err());
}

#[test]
fn matching_filename_cannot_override_conflicting_digest() {
    assert!(ordered(&samples(C, B), &meta(A, "")).is_err());
}

#[test]
fn legacy_stems_preserve_unknown_fields() {
    let text = r#"{"schema":"samples/1","extra":true,"samples":[
        {"file":"beta","custom":{"values":[1,2]}},{"file":"alpha","custom":false}
    ]}"#;
    let table = meta(A, "");
    assert_reversed(text, &table);
    let output = ordered(text, &table).unwrap();
    let doc = parse(output.as_bytes()).unwrap();
    assert_eq!(doc.get("extra").and_then(Value::bool), Some(true));
}

#[test]
fn ordered_samples_keep_original_bytes() {
    let text = format!("  {}\n", samples(A, B));
    assert_eq!(ordered(&text, &meta(A, "")).unwrap(), text);
}

#[test]
fn invalid_or_ambiguous_keys_cannot_fall_back_to_position() {
    let table = meta(A, "");
    let malformed = r#"{"samples":[{"file":"alpha","sha256":false},{"file":"beta"}]}"#;
    let repeated = r#"{"samples":[{"file":"one/alpha"},{"file":"two/alpha"}]}"#;
    assert!(ordered(malformed, &table).is_err());
    assert!(ordered(repeated, &table).is_err());
    assert!(ordered(&samples(A, B), &meta(A, B)).is_err());
    let partial = parse(br#"{"files":2,"inputs":[{"name":"alpha"}]}"#).unwrap();
    assert!(ordered(&samples(A, B), &partial).is_err());
}

#[test]
fn zero_placeholders_use_unique_names_only() {
    for zero in ["00", &"0".repeat(64)] {
        let doc = samples(zero, zero);
        assert_eq!(ordered(&doc, &meta(A, "")).unwrap(), doc);
        assert!(ordered(&doc.replace("beta", "alpha"), &meta(A, "")).is_err());
    }
}

#[test]
fn repeated_sources_accept_only_the_unchanged_proposal() {
    let table = meta(B, "");
    let inputs = mzlab_feat::store::origin_from_meta(&table).inputs;
    let doc = mzlab_feat::samples::propose_json(&inputs);
    assert_eq!(ordered(&doc, &table).unwrap(), doc);
    assert!(ordered(&doc.replace("alpha", "renamed"), &table).is_err());
}
