//! `ion_evidence` on invented spectra: the parent ions of the benzamide used by the `tp_structures` tests, and the same ions after a `+O`.

use super::super::tp_structures::structures_json;
use mzlab_core::json::{self, Value};

const PARENT: &str = "O=C(c1ccccc1)NCc1ccncc1";
const PARENT_MS2: &str = "[[105.0335,100],[93.0573,40],[77.0386,60],[92.0495,30],[51.0230,20]]";
const MOVED: &str = "[[121.0284,100],[93.0335,50],[93.0573,40],[92.0495,30]]";

fn ask(rest: &str) -> Value {
    let t = structures_json(&format!(
        "{{\"smiles\":\"{PARENT}\",\"change\":\"+O\",{rest}}}"
    ))
    .unwrap();
    json::parse(t.as_bytes()).unwrap()
}

fn ions(v: &Value) -> Vec<(f64, String, Option<String>)> {
    v.get("ion_evidence")
        .unwrap()
        .get("ions")
        .unwrap()
        .arr()
        .iter()
        .map(|i| {
            let t = |k: &str| i.get(k).and_then(Value::str).map(String::from);
            (
                i.get("parent_mz").and_then(Value::f64).unwrap(),
                t("outcome").unwrap(),
                t("cause"),
            )
        })
        .collect()
}

#[test]
fn the_key_is_absent_unless_asked_and_the_rest_does_not_change() {
    let plain = ask(&format!("\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"));
    let with = ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":true"
    ));
    assert!(plain.get("ion_evidence").is_none());
    let (Value::Obj(a), Value::Obj(b)) = (&plain, &with) else {
        panic!()
    };
    assert!(a
        .iter()
        .all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2)));
}

#[test]
fn ions_are_retained_shifted_or_unobserved_and_unassessable_without_the_acquisition() {
    let a = ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":true"
    ));
    let e = a.get("ion_evidence").unwrap();
    assert_eq!(e.get("status").and_then(Value::str), Some("unassessable"));
    assert!(e
        .get("reasons")
        .unwrap()
        .arr()
        .iter()
        .any(|r| r.str() == Some("missing_method")));
    let got = ions(&a);
    let of = |mz: f64| got.iter().find(|g| (g.0 - mz).abs() < 1e-3).unwrap();
    assert_eq!(of(105.0335).1, "shifted");
    assert_eq!(of(93.0573).1, "retained");
    assert_eq!(of(92.0495).1, "retained");
    assert_eq!(of(77.0386).1, "shifted");
    let lost = of(51.0230);
    assert_eq!(
        (lost.1.as_str(), lost.2.as_deref()),
        ("unobserved", Some("unassessable_acquisition"))
    );
}

#[test]
fn a_matched_acquisition_makes_the_absence_readable() {
    let scan = "{\"method\":\"dda\",\"instrument\":\"qtof\",\"energy\":30,\"energy_unit\":\"ev\",\"purity\":0.95,\"mz_low\":50,\"mz_high\":300,\"min_rel\":1}";
    let a = ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":{{\"parent\":{scan},\"product\":{scan}}}"
    ));
    assert_eq!(
        a.get("ion_evidence")
            .unwrap()
            .get("status")
            .and_then(Value::str),
        Some("comparable")
    );
    let cause = ions(&a)
        .into_iter()
        .find(|g| (g.0 - 51.0230).abs() < 1e-3)
        .unwrap()
        .2
        .unwrap();
    assert_ne!(cause, "unassessable_acquisition");
    // eV and NCE are never equated
    let nce = scan.replace("\"ev\"", "\"nce\"");
    let b = ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":{{\"parent\":{scan},\"product\":{nce}}}"
    ));
    let e = b.get("ion_evidence").unwrap();
    assert_eq!(e.get("status").and_then(Value::str), Some("incomparable"));
    assert!(e
        .get("reasons")
        .unwrap()
        .arr()
        .iter()
        .any(|r| r.str() == Some("energy_unit_mismatch")));
}

#[test]
fn nothing_to_compare_is_said() {
    let a = ask(&format!("\"ms2\":{MOVED},\"ion_evidence\":true"));
    assert_eq!(
        a.get("ion_evidence")
            .unwrap()
            .get("status")
            .and_then(Value::str),
        Some("no_parent_ms2")
    );
    let b = ask(&format!(
        "\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":true"
    ));
    assert_eq!(
        b.get("ion_evidence")
            .unwrap()
            .get("status")
            .and_then(Value::str),
        Some("no_product_ms2")
    );
    assert!(structures_json(&format!(
        "{{\"smiles\":\"{PARENT}\",\"change\":\"+O\",\"ion_evidence\":7}}"
    ))
    .is_err());
}
