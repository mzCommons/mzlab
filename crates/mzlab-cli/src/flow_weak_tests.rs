//! The weak candidates a detection stores beside its `.mzfeatf`: which ones the alignment of a series reads (`weakfile`, `Screen::set_file_levels`).

use std::path::PathBuf;

use crate::flow_run_tests::{fixture, flow_run, p};

/// A run of the fixture `tag` for the weak tier: its folder, the detections of the three files and the recipe of the alignment.
fn weak_run(tag: &str) -> (PathBuf, Vec<PathBuf>, mzlab_feat::recipe::Recipe) {
    let (dir, _) = fixture(tag);
    let (data, out) = (dir.join("data"), dir.join("out"));
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&data),
        "--out",
        p(&out),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let peaks = WEAK_NAMES
        .iter()
        .map(|k| out.join(format!("det-{k}.mzfeatf")))
        .collect();
    let mut index = crate::flow_base::open(&out.join("idx-s_t010.mzidx")).unwrap();
    let mut recipe = mzlab_ops::run::feat::run::recipe_for_estimated("", &mut index).unwrap();
    recipe.fill_gaps = false;
    recipe.weak_files = 1;
    (dir, peaks, recipe)
}

const WEAK_NAMES: [&str; 3] = ["s_t000", "s_t010", "s_t030"];

/// The table of `peaks` with the weak candidates stored beside them.
fn weak_align(peaks: &[PathBuf], recipe: &mzlab_feat::recipe::Recipe) -> Vec<u8> {
    let mut bytes = Vec::new();
    mzlab_ops::run::feat::run::align_to(
        &mut crate::flow_base::Files(peaks.to_vec()),
        &mzlab_core::budget::MemBudget::mb(1024.0),
        recipe,
        |k| {
            crate::flow_base::open(&peaks[k].with_file_name(format!("idx-{}.mzidx", WEAK_NAMES[k])))
        },
        &mut bytes,
    )
    .unwrap();
    bytes
}

fn weak_path(peaks: &[PathBuf], k: usize) -> String {
    format!("{}.weak", peaks[k].display())
}

/// The stored candidates of the second file and one more, which no strong peak holds.
fn planted(
    peaks: &[PathBuf],
    recipe: &mzlab_feat::recipe::Recipe,
) -> mzlab_feat::table::FileFeatures {
    let stored = std::fs::read(weak_path(peaks, 1)).unwrap();
    let mut c = mzlab_feat::weakfile::from_bytes(&stored, &recipe.weak_hash())
        .unwrap()
        .expect("the recipe of the alignment is the one of the detection");
    c.mz.push(777.7);
    c.rt.push(9.0);
    c.left.push(8.9);
    c.right.push(9.1);
    c.area.push(1e6);
    c.height.push(1e5);
    c.flags.push(mzlab_feat::table::FLAG_GOOD);
    c
}

#[test]
fn the_alignment_reads_the_weak_candidates_the_detection_stored() {
    use mzlab_feat::slabs::Stored;
    use mzlab_feat::weakfile;
    const OTHER: &str = "0123456789abcdef0123456789abcdef";
    let (dir, peaks, recipe) = weak_run("weak");
    let stored = std::fs::read(weak_path(&peaks, 1)).unwrap();
    assert!(weakfile::from_bytes(&stored, OTHER).unwrap().is_none());
    let plain = weak_align(&peaks, &recipe);

    // a candidate that the strong peaks do not hold reaches the table; the same bytes under another key are not read
    let candidates = planted(&peaks, &recipe);
    let put = |key: &str| {
        std::fs::write(weak_path(&peaks, 1), weakfile::to_bytes(&candidates, key)).unwrap()
    };
    put(&recipe.weak_hash());
    let with = weak_align(&peaks, &recipe);
    assert_ne!(with, plain, "the stored candidates are read");
    put(OTHER);
    assert_eq!(
        weak_align(&peaks, &recipe),
        plain,
        "another key is detected again"
    );
    std::fs::remove_file(weak_path(&peaks, 1)).unwrap();
    assert_eq!(
        weak_align(&peaks, &recipe),
        plain,
        "no stored candidates is detected again"
    );
    assert!(crate::flow_base::Files(peaks).weak(1).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_other_levels_than_the_first_keeps_its_weak_candidates() {
    let (dir, peaks, first) = weak_run("weak_own");
    let plain = weak_align(&peaks, &first);
    let mut own = first.clone();
    own.detect.min_height *= 2.0;
    let bytes = mzlab_feat::weakfile::to_bytes(&planted(&peaks, &first), &own.weak_hash());
    std::fs::write(weak_path(&peaks, 1), bytes).unwrap();
    assert_eq!(
        weak_align(&peaks, &first),
        plain,
        "the levels of the first file refuse them"
    );
    let mut levels = first.clone();
    levels
        .screen
        .set_file_levels(vec![first.clone(), own, first.clone()]);
    assert_ne!(
        weak_align(&peaks, &levels),
        plain,
        "the levels of the file accept them"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
