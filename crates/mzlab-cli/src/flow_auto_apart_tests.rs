//! An infusion of the parent or a pooled/QC file made with another LC method than the series (#10312): it does not make a group of its own that stops Start.

use super::tests::{f, run};
use mzlab_core::flow::auto::Facts;
use mzlab_core::flow::auto_json;

fn series() -> Vec<Facts> {
    ["blank_1", "t0_0min", "s_5min", "s_10min"]
        .iter()
        .map(|n| f(&format!("{n}.mzML"), "dda", "hr", 1))
        .collect()
}

fn other(name: &str) -> Facts {
    Facts {
        lc: "another".into(),
        ..f(name, "dda", "hr", 1)
    }
}

#[test]
fn an_infusion_of_another_method_joins_the_series_as_a_source_of_msn_and_says_so() {
    let mut files = series();
    files.push(other("parent_infusion.mzML"));
    let r = run(&files, "auto");
    assert_eq!(
        r.groups.len(),
        1,
        "{:?}",
        r.groups.iter().map(|g| &g.files).collect::<Vec<_>>()
    );
    assert!(r.groups[0]
        .files
        .contains(&"parent_infusion.mzML".to_string()));
    assert!(r.skipped.is_empty());
    let note = r.groups[0]
        .notes
        .iter()
        .find(|n| n.contains("used only for the MSn"))
        .unwrap();
    assert!(
        note.contains("another") && note.contains("MSn spectra of the parent"),
        "{note}"
    );
}

#[test]
fn a_pooled_file_of_another_method_is_left_out_with_its_reason() {
    let mut files = series();
    files.push(other("QC_pool.mzML"));
    let r = run(&files, "auto");
    assert_eq!(r.groups.len(), 1);
    assert!(!r.groups[0].files.contains(&"QC_pool.mzML".to_string()));
    let s = r.skipped.iter().find(|s| s.file == "QC_pool.mzML").unwrap();
    assert_eq!(s.reason, "other_method");
    assert!(s.detail.contains("another"), "{}", s.detail);
}

#[test]
fn the_series_alone_keeps_its_bytes_and_the_same_method_adds_no_note() {
    let alone = auto_json(&run(&series(), "auto"));
    let mut same = series();
    same.push(f("parent_infusion.mzML", "dda", "hr", 1));
    let r = run(&same, "auto");
    assert_eq!(r.groups.len(), 1);
    assert!(r.groups[0]
        .notes
        .iter()
        .all(|n| !n.contains("used only for the MSn")));
    // control: a file of another method that is a sample (no infusion or QC word) is not folded in
    let mut sample = series();
    sample.push(other("late_15min.mzML"));
    assert_eq!(run(&sample, "auto").groups.len(), 2);
    assert_eq!(alone, auto_json(&run(&series(), "auto")));
}
