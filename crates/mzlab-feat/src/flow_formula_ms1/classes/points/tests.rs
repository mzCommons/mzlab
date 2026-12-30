use super::*;
use crate::flow_formula_ms1::ms1_join;
use serde_json::json;

const HEAD: &str = "id,mz,rt,datafile:first:area,datafile:second:area\n";

fn hit(id: &str, formula: &str) -> String {
    json!({"id":id,"result":{"chosen":0,"candidates":[{"formula":formula,"rdb":0}]}}).to_string()
}

#[test]
fn points_keep_source_rows_and_distinguish_zero_from_absent() {
    let table = format!("{HEAD}a,42,1,1,\nb,61,2,2,8\nc,72,3,3,9\nd,83,4,4,0\ne,94,5,,7\n");
    let formulas = ms1_join(&[
        hit("e", "CH4"),
        hit("d", "C2H7NO"),
        hit("c", "H2O"),
        json!({"id":"b","result":{"chosen":0,"candidates":[{},{}]}}).to_string(),
        hit("a", "CH4"),
    ]);
    let load = |i| plot(table.as_bytes(), formulas.as_bytes(), &Limits::default(), i);
    let p = load(1).unwrap();
    assert_eq!(p.sample(), "second");
    assert_eq!(p.report().samples[1].ambiguous, 1);
    assert_eq!(p.report().samples[1].classes["HO"].area, 9.);
    assert_eq!(
        p.points().collect::<Vec<_>>(),
        [
            Point {
                row: 3,
                id: "d",
                class: "CHON",
                oc: 0.5,
                hc: 3.5,
                area: 0.
            },
            Point {
                row: 4,
                id: "e",
                class: "CH",
                oc: 0.,
                hc: 4.,
                area: 7.
            },
        ]
    );
    let first = load(0).unwrap();
    assert_eq!(
        first.points().map(|p| (p.row, p.area)).collect::<Vec<_>>(),
        [(0, 1.), (3, 4.)]
    );
    assert!(load(2).is_err());
}

#[test]
fn ten_thousand_coincident_points_remain_individually_linked() {
    let mut table = String::from(HEAD);
    let mut rows = Vec::new();
    for i in 0..10_000 {
        table.push_str(&format!("f{i},42,1,{i},\n"));
        rows.push(hit(&format!("f{i}"), "CH4"));
    }
    rows.reverse();
    let p = plot(
        table.as_bytes(),
        ms1_join(&rows).as_bytes(),
        &Limits::default(),
        0,
    )
    .unwrap();
    assert_eq!(p.points().count(), 10_000);
    for (i, point) in p.points().enumerate() {
        assert_eq!(point.id, format!("f{i}"));
        assert_eq!(point.area, i as f64);
    }
}
