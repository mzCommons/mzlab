//! The order of the rows of `attrib/1`. Synthetic values only.

use mzlab_core::json::{parse, Value};
use mzlab_feat::attrib;
use mzlab_feat::samples::propose;
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const FILES: [&str; 2] = ["a.mzML", "b.mzML"];

/// `"order":"evidence"`: a row seen in two files goes before a higher row seen in one, in all the views; ids and keys stay with their row.
#[test]
fn the_rows_come_with_the_best_evidence_first_when_asked() {
    // rows (m/z, state and height in the two files)
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, cells) in [
        (200.1, [(CELL_DETECTED, 9e5), (CELL_ABSENT, 0.0)]),
        (300.2, [(CELL_DETECTED, 1e4), (CELL_DETECTED, 1e4)]),
        (400.3, [(CELL_DETECTED, 1e4), (CELL_DETECTED, 2e4)]),
    ] {
        t.mz.push(mz);
        t.rt.push(5.0);
        for (state, height) in cells {
            t.area.push(f64::from(height) * 100.0);
            t.height.push(height);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state.push(state);
        }
    }
    let samples = propose(&FILES.map(|n| (n.to_string(), format!("hash-{n}"))));
    let doc = |req: &str| parse(attrib::route(&t, &samples, req).unwrap().as_bytes()).unwrap();
    let ids = |v: &Value, k: &str| -> Vec<f64> {
        let rows = v.get(k).unwrap().arr().iter();
        rows.map(|r| r.get("id").and_then(Value::f64).unwrap())
            .collect()
    };
    let (plain, best) = (doc("{}"), doc(r#"{"order":"evidence"}"#));
    for view in ["rows", "measures", "evidence"] {
        assert_eq!(ids(&plain, view), [1.0, 2.0, 3.0], "{view}");
        assert_eq!(ids(&best, view), [3.0, 2.0, 1.0], "{view}");
    }
    let at = best.get("order").unwrap().arr().iter();
    assert_eq!(
        at.filter_map(Value::f64).collect::<Vec<_>>(),
        [2.0, 1.0, 0.0]
    );
    assert!(plain.get("order").is_none());
    let uid = |v: &Value, i: usize| v.get("rows").unwrap().arr()[i].get("row_uid").cloned();
    assert_eq!(uid(&plain, 2), uid(&best, 0));
    let table = doc(r#"{"order":"table"}"#);
    assert_eq!(ids(&table, "rows"), ids(&plain, "rows"));
    assert!(attrib::route(&t, &samples, r#"{"order":"mz"}"#).is_err());
}
