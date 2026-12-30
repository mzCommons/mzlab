//! Synthetic tied hits. The annotation keeps the original library identity.
use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_level::level_text;

fn row(names: &[&str], last: (f64, u32)) -> Value {
    let hits = names.iter().enumerate().map(|(i, name)| {
        let (score, shared) = if i+1 == names.len() { last } else { (0.98, 8) };
        format!(r#"{{"query":"1","name":"{name}","inchikey":"AAAAAAAAAAAAAA-XXXXXXXXXX-N","algorithm":"spectral_entropy","score":{score},"shared":{shared},"mass_ppm":2,"library_peaks":30}}"#)
    }).collect::<Vec<_>>().join(",");
    let json = format!(r#"{{"format":"candidates/1","hits":[{hits}]}}"#);
    let result = level_text(&[json.as_bytes()], &[]).unwrap();
    parse(result.as_bytes()).unwrap().get("rows").unwrap().arr()[0].clone()
}

const A: &str = "PC 16:0/18:1";
const B: &str = "PC 18:1/16:0";

#[test]
fn position_ties_keep_the_source_and_only_share_unordered_chains() {
    for names in [[A, B], [B, A]] {
        let r = row(&names, (0.98, 8));
        for (key, want) in [
            ("common_label", "PC 16:0_18:1"),
            ("name", names[0]),
            ("entry", "AAAAAAAAAAAAAA-XXXXXXXXXX-N"),
            ("level", "3a"),
        ] {
            assert_eq!(r.get(key).and_then(Value::str), Some(want), "{key}");
        }
    }
}

#[test]
fn a_fifth_hit_counts_before_truncation() {
    let mut names = [A, B, "PC 16:0_18:1", "PC 16:0/18:1(9Z)", "PC 14:0/20:1"];
    for _ in 0..names.len() {
        let r = row(&names, (0.98, 8));
        assert_eq!(r.get("common_label").and_then(Value::str), Some("PC 34:1"));
        assert_eq!(r.get("rivals").unwrap().arr().len(), 3);
        names.rotate_left(1);
    }
}

#[test]
fn lower_scores_failed_gates_duplicates_and_unrelated_names_do_not_make_a_label() {
    for (names, last) in [
        ([A, B], (0.97999, 8)),
        ([A, B], (0.98, 1)),
        ([A, A], (0.98, 8)),
        ([A, "PE 16:0/18:1"], (0.98, 8)),
        (["alpha", "beta"], (0.98, 8)),
    ] {
        assert!(row(&names, last).get("common_label").is_none());
    }
}
