//! `detail` on invented spectra: the amide of the `tp_structures` tests, one case for each level and each way to have no level.
use super::super::tp_structures::structures_json;
use mzlab_core::json::{self, Out, Value};

const PARENT: &str = "O=C(c1ccccc1)NCc1ccncc1";
const PARENT_MS2: &str = "[[105.0335,100],[93.0573,40],[77.0386,60],[92.0495,30]]";
const MOVED: &str = "[[121.0284,100],[93.0335,50],[93.0573,40],[92.0495,30]]";

fn ask_for(smiles: &str, rest: &str) -> Value {
    let t = structures_json(&format!(
        "{{\"smiles\":\"{smiles}\",\"detail\":true,\"hypothesis\":true,{rest}}}"
    ))
    .unwrap();
    json::parse(t.as_bytes()).unwrap()
}

fn ask(rest: &str) -> Value {
    ask_for(PARENT, rest)
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap()
}

fn written(v: &Value) -> String {
    let mut o = Out::default();
    json::write_value(&mut o, v);
    o.0
}

/// The cases of `the_level_is_the_tier_everywhere`: the request, the level and the reason.
const CASES: [(&str, &str, Option<&str>); 4] = [
    ("\"change\":\"+O\",\"ms2\":[[121.0284,100],[93.0335,50],[93.0573,40],[92.0495,30]],\"parent_ms2\":[[105.0335,100],[93.0573,40],[77.0386,60],[92.0495,30]]", "answer", None),
    ("\"change\":\"+O\",\"ms2\":[[51.0229,100]],\"parent_ms2\":[[105.0335,100],[93.0573,40]]", "hypothesis", None),
    ("\"change\":\"+O\"", "none", Some("no_ms2")),
    ("\"change\":\"+O\",\"ms2\":[[70.5,100]]", "none", Some("nothing_separates")),
];

#[test]
fn the_level_is_the_tier_everywhere() {
    for (rest, level, reason) in CASES {
        let a = ask(rest);
        let (d, h) = (a.get("detail").unwrap(), a.get("hypothesis").unwrap());
        assert_eq!(text(d, "level"), level, "{rest}");
        assert_eq!(text(h, "tier"), level, "{rest}");
        assert_eq!(d.get("reason").and_then(Value::str), reason, "{rest}");
        assert_eq!(h.get("reason").and_then(Value::str), reason, "{rest}");
        assert_eq!(d.get("delta").and_then(Value::f64), Some(15.9949));
        assert_eq!(text(d.get("composition").unwrap(), "formula"), "C13H12N2O2");
        assert_eq!(text(d.get("composition").unwrap(), "from"), "change");
    }
}

#[test]
fn the_zone_is_the_one_the_tier_names_and_none_has_no_zone() {
    let [answer, order, nothing, _] = [0, 1, 2, 3].map(|i| ask(CASES[i].0));
    assert_eq!(
        answer.get("detail").unwrap().get("zone"),
        answer.get("hypothesis").unwrap().get("zone")
    );
    let first: Vec<&Value> = order
        .get("hypothesis")
        .unwrap()
        .get("zones")
        .unwrap()
        .arr()
        .iter()
        .filter(|z| z.get("rank").and_then(Value::f64) == Some(1.0))
        .map(|z| z.get("atoms").unwrap())
        .collect();
    let zones: Vec<&Value> = order
        .get("detail")
        .unwrap()
        .get("zone")
        .unwrap()
        .arr()
        .iter()
        .collect();
    assert!(!zones.is_empty() && zones == first);
    assert!(nothing
        .get("detail")
        .unwrap()
        .get("zone")
        .unwrap()
        .is_null());
}

#[test]
fn a_structure_is_named_only_when_the_answer_is_one() {
    for (rest, _, _) in CASES {
        let a = ask(rest);
        let d = a.get("detail").unwrap();
        let named = !d.get("structure").unwrap().is_null();
        assert_eq!(named, text(&a, "answer") == "structure", "{rest}");
        let leading = d
            .get("alternatives")
            .unwrap()
            .arr()
            .iter()
            .filter(|x| text(x, "status") == "leading")
            .count();
        assert_eq!(leading, usize::from(named), "{rest}");
    }
}

#[test]
fn every_alternative_is_kept_or_left_out_with_its_reason() {
    let a = ask(CASES[0].0);
    let list = a.get("detail").unwrap().get("alternatives").unwrap().arr();
    assert_eq!(list.len(), a.get("structures").unwrap().arr().len());
    for x in list {
        let reasons: Vec<&str> = x
            .get("reasons")
            .unwrap()
            .arr()
            .iter()
            .filter_map(Value::str)
            .collect();
        match text(x, "status") {
            "kept" => assert_eq!(reasons, ["not_separable"]),
            "excluded" => {
                assert!(reasons[0] == "contradicted_by_ion" || reasons[0] == "no_separating_ion")
            }
            s => panic!("{s}"),
        }
        // an ion is named exactly when the reason says it contradicts
        assert_eq!(
            x.get("ion").is_some(),
            reasons.contains(&"contradicted_by_ion")
        );
    }
    // the kept ones come first, and the ion named is a peak of the product that was measured
    let status: Vec<&str> = list.iter().map(|x| text(x, "status")).collect();
    assert!(status
        .windows(2)
        .all(|w| !(w[0] == "excluded" && w[1] == "kept")));
    assert!(status.contains(&"kept") && status.contains(&"excluded"));
    let ion = list.iter().find_map(|x| x.get("ion")).unwrap();
    assert!([121.0284, 93.0335, 93.0573, 92.0495]
        .contains(&ion.get("mz").and_then(Value::f64).unwrap()));
}

#[test]
fn no_word_of_probability_and_no_ion_absence_in_the_record() {
    for (rest, _, _) in CASES {
        let d = written(ask(rest).get("detail").unwrap());
        for word in ["probab", "95%", "water", "absen", "diagnostic"] {
            assert!(!d.contains(word), "{word} in {d}");
        }
    }
}

#[test]
fn a_change_with_no_structure_has_a_level_and_a_reason() {
    let a = ask_for("CCO", "\"change\":\"+C9H9\"");
    let d = a.get("detail").unwrap();
    assert_eq!((text(d, "level"), text(d, "reason")), ("none", "change"));
    assert!(d.get("alternatives").unwrap().arr().is_empty());
    let b = ask(&format!(
        "\"product\":\"C13H12N2O2\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"
    ));
    assert_eq!(
        text(b.get("detail").unwrap().get("composition").unwrap(), "from"),
        "formula"
    );
}

#[test]
fn hydration_is_not_ordered_in_the_detail_either() {
    let t = structures_json(
        r#"{"smiles":"O=C1CCC(O1)c1ccc(cc1)C1CCC(=O)N1","change":"+H2O","ms2":[[70.5,100]],"detail":true}"#,
    );
    let v = json::parse(t.unwrap().as_bytes()).unwrap();
    let d = v.get("detail").unwrap();
    assert_eq!(
        (text(d, "level"), text(d, "reason")),
        ("none", "change_not_ordered")
    );
}

#[test]
fn the_detail_only_adds_a_key() {
    let rest = format!("\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}");
    let plain = structures_json(&format!("{{\"smiles\":\"{PARENT}\",{rest}}}")).unwrap();
    let with = structures_json(&format!(
        "{{\"smiles\":\"{PARENT}\",\"detail\":true,{rest}}}"
    ))
    .unwrap();
    let at = with.find(",\"detail\":").unwrap();
    assert_eq!(format!("{}}}", &with[..at]), plain);
}
