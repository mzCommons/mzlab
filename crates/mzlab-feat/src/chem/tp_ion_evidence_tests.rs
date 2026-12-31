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
    // one pair is never a diagnostic absence
    assert_eq!(cause, "matched_absent");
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

const SCAN: &str = "\"method\":\"dda\",\"instrument\":\"qtof\",\"energy\":30,\"energy_unit\":\"ev\",\"purity\":0.95,\"mz_low\":50,\"mz_high\":300,\"min_rel\":1";

fn consensus_of(v: &Value, mz: f64) -> String {
    v.get("ion_evidence")
        .unwrap()
        .get("ions")
        .unwrap()
        .arr()
        .iter()
        .find(|i| (i.get("parent_mz").and_then(Value::f64).unwrap() - mz).abs() < 1e-3)
        .and_then(|i| i.get("consensus"))
        .and_then(Value::str)
        .unwrap()
        .to_string()
}

fn with_replicates(product_scan: &str, replicates: &str) -> Value {
    ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":{{\"parent\":{{{SCAN},\"scan\":\"p\"}},\"product\":{{{SCAN}{product_scan}}},\"replicates\":[{replicates}]}}"
    ))
}

#[test]
fn scan_ids_are_kept_and_one_scan_never_says_reproducibly_missing() {
    let one = with_replicates(",\"scan\":\"t1\"", "");
    let e = one.get("ion_evidence").unwrap();
    assert_eq!(
        e.get("scans").unwrap().get("parent").and_then(Value::str),
        Some("p")
    );
    assert_eq!(
        e.get("scans").unwrap().get("product").unwrap().arr().len(),
        1
    );
    assert_eq!(consensus_of(&one, 51.0230), "unassessable");
    assert_eq!(consensus_of(&one, 93.0573), "observed");
    // no ID given: the key is there and says so, and the scan is not counted
    let none = ask(&format!(
        "\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":true"
    ));
    let e = none.get("ion_evidence").unwrap();
    assert!(e.get("scans").unwrap().get("parent").unwrap().is_null());
    assert!(e
        .get("scans")
        .unwrap()
        .get("product")
        .unwrap()
        .arr()
        .is_empty());
}

#[test]
fn reproducibly_missing_needs_two_distinct_comparable_scans() {
    let rep = |id: &str| format!("{{{SCAN},\"scan\":\"{id}\",\"ms2\":{MOVED}}}");
    let two = with_replicates(",\"scan\":\"t1\"", &rep("t2"));
    assert_eq!(consensus_of(&two, 51.0230), "reproducibly_missing");
    assert_eq!(consensus_of(&two, 93.0573), "observed");
    // the same scan again is one scan
    let same = with_replicates(",\"scan\":\"t1\"", &rep("t1"));
    assert_eq!(consensus_of(&same, 51.0230), "unassessable");
    // a replicate where the ion is seen contradicts the absence
    let seen =
        format!("{{{SCAN},\"scan\":\"t2\",\"ms2\":[[121.0284,100],[93.0335,50],[51.0230,40]]}}");
    let split = with_replicates(",\"scan\":\"t1\"", &seen);
    assert_eq!(consensus_of(&split, 51.0230), "disagreement");
    // another energy is incomparable: it is told and not counted
    let other = format!(
        "{{{},\"scan\":\"t2\",\"ms2\":{MOVED}}}",
        SCAN.replace("\"energy\":30", "\"energy\":60")
    );
    let mixed = with_replicates(",\"scan\":\"t1\"", &other);
    assert_eq!(consensus_of(&mixed, 51.0230), "unassessable");
    let r = mixed
        .get("ion_evidence")
        .unwrap()
        .get("replicates")
        .unwrap()
        .arr();
    assert_eq!(
        r[0].get("status").and_then(Value::str),
        Some("incomparable")
    );
}

#[test]
fn a_replicate_needs_its_scan_id_and_its_peaks() {
    for bad in [
        format!("{{{SCAN},\"ms2\":{MOVED}}}"),
        format!("{{{SCAN},\"scan\":\"t2\"}}"),
    ] {
        let r = structures_json(&format!(
            "{{\"smiles\":\"{PARENT}\",\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2},\"ion_evidence\":{{\"replicates\":[{bad}]}}}}"
        ));
        assert!(r.is_err(), "{bad}");
    }
}

#[test]
fn isotope_peaks_share_a_group_and_are_counted_once() {
    // the parent has 105.0335 and its isotope 106.0369 (weaker); the product keeps both, moved
    let parent = "[[105.0335,100],[106.0369,7],[93.0573,40]]";
    let product = "[[121.0284,100],[122.0318,7],[93.0573,40]]";
    let a = ask(&format!(
        "\"ms2\":{product},\"parent_ms2\":{parent},\"ion_evidence\":{{\"parent\":{{{SCAN}}},\"product\":{{{SCAN}}}}}"
    ));
    let e = a.get("ion_evidence").unwrap();
    let ions = e.get("ions").unwrap().arr();
    let group = |mz: f64| {
        ions.iter()
            .find(|i| (i.get("parent_mz").and_then(Value::f64).unwrap() - mz).abs() < 1e-3)
            .and_then(|i| i.get("group").and_then(Value::f64))
    };
    assert!(group(105.0335).is_some());
    assert_eq!(group(105.0335), group(106.0369));
    assert!(group(93.0573).is_none());
    // two peaks, one group: shifted counts once
    assert_eq!(
        e.get("counts").unwrap().get("shifted").and_then(Value::f64),
        Some(1.0)
    );
}
