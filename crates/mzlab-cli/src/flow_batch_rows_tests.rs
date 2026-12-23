//! `flow batch --set flt.blank_ratio=N`: the exported table holds the rows the filter keeps, the table of the run holds them all.

use mzlab_core::json::Value;

use super::{batch, csv, dir, group, series};

#[test]
fn the_blank_switch_filters_the_table_of_the_batch() {
    let root = dir("rows");
    let rows = |out: &str, sets: &[&str]| {
        let args: Vec<&str> = sets.iter().flat_map(|s| ["--set", *s]).collect();
        let (code, doc) = batch(&root, &series(), out, &args);
        assert_eq!(code, 0, "{sets:?}");
        let g = group(&doc);
        assert_eq!(g.get("state").and_then(Value::str), Some("complete"));
        (
            csv(&root, out).lines().count() - 1,
            root.join(out).join("g1/run/flt.json").exists(),
            std::fs::read(root.join(out).join("g1/run/gap.mzfeat")).unwrap(),
        )
    };
    let (all, no_view, table) = rows("all", &[]);
    assert!(all > 0 && !no_view);
    // the blank has the peaks of the samples: a low ratio keeps the rows, ten times the blank drops them
    let (low, view, same) = rows("low", &["flt.blank_ratio=0.1"]);
    assert!(low == all && view && same == table);
    let (high, view, same) = rows("high", &["flt.blank_ratio=10"]);
    assert!(high < all && view && same == table, "{high} of {all}");
    // no QC file: the rule stays out and the batch still gives its table
    let (qc, view, _) = rows("qc", &["flt.qc_cv_max=30"]);
    assert!(qc == all && !view);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_unreadable_blank_does_not_take_the_table_away() {
    let root = dir("rows_bad");
    let mut files = series();
    files[0].1 = vec![7u8; 4000];
    let (code, doc) = batch(&root, &files, "out", &["--set", "flt.blank_ratio=3"]);
    assert_eq!(code, 1);
    let g = group(&doc);
    assert_eq!(g.get("state").and_then(Value::str), Some("partial"));
    assert!(csv(&root, "out").lines().count() > 1);
    let _ = std::fs::remove_dir_all(&root);
}
