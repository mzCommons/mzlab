//! Tests of the replicate parameters written for `quant.targets` by `flow auto --tp`.

use super::*;

fn s(file: &str, kind: &str, minutes: Option<f64>) -> Sample {
    let mut x = Sample::new(file, "", 1);
    x.kind = kind.into();
    x.set_time(minutes, "min");
    x
}

#[test]
fn replicates_of_a_point_and_the_controls_become_the_lists() {
    let list = [
        s("a1.mzML", "sample", Some(60.0)),
        s("a2.mzML", "sample", Some(60.0)),
        s("b1.mzML", "sample", Some(120.0)),
        s("z.mzML", "blank", None),
        s("t0.mzML", "sample", Some(0.0)),
    ];
    let p = params(&list);
    assert_eq!(p.len(), 3);
    assert_eq!(p[1], ("blank_pattern", "\"t0.*,z.*\"".to_string()));
    assert_eq!(p[2], ("replicate_groups", "\"a1.*,a2.*\"".to_string()));
}

#[test]
fn replicates_without_a_time_are_one_point() {
    let list = [
        s("d1.raw", "sample", None),
        s("d2.raw", "sample", None),
        s("d3.raw", "sample", None),
        s("s1.raw", "blank", None),
    ];
    let p = params(&list);
    assert_eq!(p[1], ("blank_pattern", "\"s1.*\"".to_string()));
    assert_eq!(p[2], ("replicate_groups", "\"d1.*,d2.*,d3.*\"".to_string()));
}

#[test]
fn the_values_are_json_the_plan_can_hold() {
    let list = [
        s("d1.raw", "sample", None),
        s("d\"2.raw", "sample", None),
        s("s1.raw", "blank", None),
    ];
    let text: Vec<String> = params(&list)
        .iter()
        .map(|(k, v)| format!("\"{k}\":{v}"))
        .collect();
    let j = crate::json::parse(format!("{{{}}}", text.join(",")).as_bytes()).unwrap();
    assert_eq!(j.get("blank_pattern").and_then(|v| v.str()), Some("s1.*"));
    assert_eq!(
        j.get("replicate_groups").and_then(|v| v.str()),
        Some("d1.*,d\"2.*")
    );
}

#[test]
fn no_replicates_no_controls_or_a_glob_character_plan_nothing() {
    assert!(params(&[
        s("a.mzML", "sample", Some(60.0)),
        s("z.mzML", "blank", None)
    ])
    .is_empty());
    assert!(params(&[
        s("a1.mzML", "sample", Some(60.0)),
        s("a2.mzML", "sample", Some(60.0))
    ])
    .is_empty());
    let odd = [
        s("a*1.mzML", "sample", Some(60.0)),
        s("a2.mzML", "sample", Some(60.0)),
        s("z.mzML", "blank", None),
    ];
    assert!(params(&odd).is_empty());
}
