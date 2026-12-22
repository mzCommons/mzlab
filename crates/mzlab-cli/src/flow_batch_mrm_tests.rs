//! The MRM group of `flow batch`: `features.mrm` and its CSV with no transition list asked, partial when a file is damaged, the same bytes for any number
//! of workers, one file with the columns of many. Invented transitions (`crate::flow_mrm::tests::mrm_mzml`).

use super::*;
use crate::flow_mrm::tests::mrm_mzml;

const A: (f64, f64) = (300.1, 100.1);
const B: (f64, f64) = (310.2, 120.3);

/// Three files: the second one has no transition B.
fn series() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("blank_1.mzML", mrm_mzml(&[(A, 3.0, 0.0), (B, 5.0, 0.0)])),
        ("s_t10.mzML", mrm_mzml(&[(A, 3.0, 9e3)])),
        ("s_t30.mzML", mrm_mzml(&[(A, 3.02, 5e3), (B, 5.0, 8e3)])),
    ]
}

fn run(root: &Path, files: &[(&str, Vec<u8>)], out: &str, extra: &[&str]) -> (u8, Value) {
    batch_of(root, files, "mrm", out, extra)
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::str)
}

#[test]
fn an_mrm_group_needs_no_transition_list() {
    let root = dir("mrm");
    let (code, doc) = run(&root, &series(), "out", &[]);
    let g = group(&doc);
    assert_eq!((code, text(g, "state")), (0, Some("complete")));
    let t = g.get("table").unwrap();
    assert_eq!(text(t, "rt_correction"), Some("none: MRM"));
    let c = g.get("cells").unwrap();
    assert_eq!(text(c, "unit"), Some("counts x s"));
    assert_eq!(text(c, "area_from"), Some("chromatogram"));
    let table = std::fs::read(root.join("out/g1/run/mrm.mzfeat")).unwrap();
    let t = mzlab_feat::store::read_table(&table).unwrap().0;
    assert_eq!(
        (t.mz.as_slice(), t.q3.as_slice()),
        (&[A.0, B.0][..], &[A.1, B.1][..])
    );
    assert_eq!(csv(&root, "out").lines().count(), 3, "a head and two rows");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_damaged_mrm_file_leaves_the_group_partial() {
    let root = dir("mrm_bad");
    let mut files = series();
    files.push(("s_t05.mzML", vec![7u8; 4000]));
    let (code, doc) = run(&root, &files, "out", &[]);
    let g = group(&doc);
    assert_eq!((code, text(g, "state")), (1, Some("partial")));
    assert_eq!(state_of(g, "s_t05.mzML"), "error");
    assert_eq!(state_of(g, "s_t30.mzML"), "done");
    // the table is the one of the good files alone
    run(&root, &series(), "good", &[]);
    assert_eq!(csv(&root, "out"), csv(&root, "good"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_mrm_files_do_not_depend_on_the_number_of_workers() {
    let root = dir("mrm_workers");
    run(&root, &series(), "w1", &["--workers", "1"]);
    run(&root, &series(), "w4", &["--workers", "4"]);
    for f in ["mrm.mzfeat", "csv.csv"] {
        let read = |out: &str| std::fs::read(root.join(out).join("g1/run").join(f)).unwrap();
        assert_eq!(read("w1"), read("w4"), "{f}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_mrm_file_gives_the_columns_of_many() {
    let root = dir("mrm_one");
    let (code, one) = run(&root, &series()[2..], "one", &[]);
    assert_eq!(code, 0);
    let t = group(&one).get("table").unwrap();
    assert_eq!(text(t, "rt_correction"), Some("none: one file"));
    run(&root, &series(), "many", &[]);
    let head = |out: &str| csv(&root, out).lines().next().unwrap().to_string();
    let (one, many) = (head("one"), head("many"));
    let first = |h: &str| h.split(',').take(6).collect::<Vec<_>>().join(",");
    assert_eq!(first(&one), first(&many));
    assert_eq!(one.split(',').count() + 2 * 3, many.split(',').count());
    let _ = std::fs::remove_dir_all(&root);
}
