//! The trials of a sweep: how the values are read, the names of the folders, the two ways to combine them, and what the trials have in common.

use super::*;
use crate::flow::parse;
use crate::json::parse as json;
use crate::step::registry_from_value;

fn values(text: &str) -> Vec<String> {
    let v = vary(text).unwrap().values.into_iter();
    v.map(|v| v.unwrap_or_else(|| AUTO.into())).collect()
}

fn ids(t: &[Trial]) -> Vec<&str> {
    t.iter().map(|t| t.id.as_str()).collect()
}

#[test]
fn fine_ranges_keep_distinct_trials_and_negative_offsets() {
    assert_eq!(
        values("gap.rt_tol=0:3e-10:1e-10"),
        ["0", "0.0000000001", "0.0000000002", "0.0000000003"]
    );
    assert_eq!(
        values("gap.rt_tol=-1e-10:1:1"),
        ["-0.0000000001", "0.9999999999"]
    );
    assert_eq!(values("gap.rt_tol=1e-10:0:-1e-10"), ["0.0000000001", "0"]);
}

#[test]
fn the_values_are_a_list_a_range_or_auto() {
    assert_eq!(values("det.x=1,2.5,2.5,auto"), ["1", "2.5", "auto"]);
    assert_eq!(values("det.x=1:3:1,10"), ["1", "2", "3", "10"]);
    assert_eq!(
        values("det.x=0.1:0.5:0.1"),
        ["0.1", "0.2", "0.3", "0.4", "0.5"]
    );
    assert_eq!(values("det.x=3:1:-1"), ["3", "2", "1"]);
    assert_eq!(values("det.x=1:3.5:1"), ["1", "2", "3"]);
    assert_eq!(values("det.w=0.1,2;0.2,3"), ["0.1,2", "0.2,3"]);
    assert_eq!(values("det.algorithm=a:b:c"), ["a:b:c"]);
    for bad in [
        "det.x",
        "det=1",
        ".x=1",
        "det.=1",
        "det.x=",
        "det.x=1,,2",
        "det.x=1:3:0",
        "det.x=1:3:-1",
        "det.x=0:1:1e-6",
    ] {
        assert!(vary(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_trials_are_every_combination_or_one_parameter_at_a_time() {
    let v = [vary("a.x=auto,1").unwrap(), vary("b.y=5,6").unwrap()];
    let grid = trials(&v, false, 10).unwrap();
    assert_eq!(ids(&grid), ["b.y=5", "b.y=6", "a.x=1_b.y=5", "a.x=1_b.y=6"]);
    assert_eq!(grid[0].sets(&v), ["b.y=5"]);
    assert_eq!(grid[3].sets(&v), ["a.x=1", "b.y=6"]);
    let one = trials(&v, true, 10).unwrap();
    assert_eq!(ids(&one), ["base", "a.x=1", "b.y=5", "b.y=6"]);
    assert!(one[0].sets(&v).is_empty());
    assert!(trials(&v, false, 3).unwrap_err().starts_with("4 trials"));
    let twice = [v[0].clone(), v[0].clone()];
    assert!(trials(&twice, false, 10).is_err());
}

#[test]
fn a_folder_name_is_safe_and_does_not_mix_two_trials() {
    let of = |text: &str| {
        let v = [vary(text).unwrap()];
        trials(&v, false, 100).unwrap().remove(0).id
    };
    assert_eq!(of("a.x=-0.5"), "a.x=-0.5");
    let (slash, colon) = (of("a.x=b/../c"), of("a.x=b:..:c"));
    assert!(slash != colon && !slash.contains('/') && !colon.contains(':'));
    // one folder on a disk that ignores the case
    assert_ne!(of("a.x=B").to_lowercase(), of("a.x=b"));
    assert!(!of("a.x=b.").ends_with('.'));
    let long = of(&format!("a.x={}", "z".repeat(300)));
    assert_eq!(long.len(), NAME_MAX);
}

#[test]
fn the_steps_before_the_changed_parameter_are_counted_once() {
    let lists = json(include_bytes!("../../../../docs/schemi/steps-1.json")).unwrap();
    let reg = registry_from_value(&lists).unwrap();
    let plan = |det: &str, ali: &str| {
        let text = format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"a.mzidx","sha256":"","type":"index"}}],"steps":[
            {{"id":"det","step":"features.detect@1","in":{{"index":"a.mzidx"}},"params":{{{det}}}}},
            {{"id":"ali","step":"features.align@1","in":{{"features":"det.features"}},"params":{{{ali}}}}}]}}"#
        );
        parse(text.as_bytes()).unwrap()
    };
    let (a, b) = (plan("", ""), plan("", r#""rt_gap":0.3"#));
    let c = plan(r#""min_height":7"#, "");
    assert_eq!(work([("g1", &a), ("g1", &b)], &reg), (4, 3));
    assert_eq!(work([("g1", &a), ("g1", &c)], &reg), (4, 4));
    // another group has files of its own
    assert_eq!(work([("g1", &a), ("g2", &a)], &reg), (4, 4));
}
