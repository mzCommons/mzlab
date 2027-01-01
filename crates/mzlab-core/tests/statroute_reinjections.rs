//! The statistics routes of the page do not count a re-injection of a sample as a replicate (`injections`, the rule of `table.stats`). Invented values.

use mzlab_core::json::{parse, Value};
use mzlab_core::statroute::stat_route;

fn post(path: &str, extra: &str, injections: &str) -> Value {
    let body = format!(
        r#"{{"matrix":[[10,10,500,900,520]],"roles":["blank","blank","sample","sample","sample"]{extra},"injections":{injections}}}"#
    );
    parse(stat_route(path, &body).unwrap().unwrap().as_bytes()).unwrap()
}

/// File 3 is the re-injection of file 2: the ID read from a name keeps its `-R`.
const AGAIN: &str =
    r#"[{},{},{"sample":"S1"},{"sample":"S1-R","reinjection":true},{"sample":"S2"}]"#;
const NONE: &str = "[]";

fn left_out(v: &Value) -> Vec<f64> {
    v.get("reinjections").map_or(Vec::new(), |r| {
        r.arr().iter().filter_map(Value::f64).collect()
    })
}

#[test]
fn the_blank_filter_counts_the_sample_once() {
    let detections = |v: &Value| {
        v.get("rows").unwrap().arr()[0]
            .get("n_above")
            .unwrap()
            .f64()
            .unwrap()
    };
    let all = post("api/stat/blank", "", NONE);
    assert_eq!((detections(&all), left_out(&all)), (3.0, vec![]));
    let one = post("api/stat/blank", "", AGAIN);
    assert_eq!((detections(&one), left_out(&one)), (2.0, vec![3.0]));
}

#[test]
fn the_reference_difference_neither_treats_it_nor_takes_it_as_reference() {
    let times = r#","times":[null,null,10,0,20],"groups":[null,null,null,null,null]"#;
    let doc = post("api/stat/reference", times, AGAIN);
    let list = |k: &str| {
        doc.get(k)
            .unwrap()
            .arr()
            .iter()
            .filter_map(Value::f64)
            .collect::<Vec<_>>()
    };
    assert_eq!(list("reference"), [0.0, 1.0]);
    assert_eq!(list("treated"), [2.0, 4.0]);
    assert_eq!(left_out(&doc), [3.0]);
}

#[test]
fn the_same_sample_id_in_another_series_is_another_vial() {
    let other = r#"[{},{},{"sample":"S1","series":"P"},{"sample":"S1","series":"Q","reinjection":true},{"sample":"S2"}]"#;
    assert_eq!(
        left_out(&post("api/stat/blank", "", other)),
        Vec::<f64>::new()
    );
}

#[test]
fn a_list_of_another_length_is_refused() {
    let body = r#"{"matrix":[[1,2]],"roles":["blank","sample"],"injections":[{}]}"#;
    assert!(stat_route("api/stat/blank", body).unwrap().is_err());
}
