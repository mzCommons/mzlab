//! Close isomers: two peaks 0.06 min apart in every file are one row with the RT gap of the alignment and two rows with `split_gap`.

use mzlab_feat::align::{align, AlignParams};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD};

/// A file with `peaks` (RT) at the same m/z.
fn file(peaks: &[f32]) -> FileFeatures {
    let mut f = FileFeatures::default();
    for &rt in peaks {
        f.mz.push(300.1);
        f.rt.push(rt);
        f.left.push(rt - 0.03);
        f.right.push(rt + 0.03);
        f.area.push(1e6);
        f.height.push(2e5);
        f.flags.push(FLAG_GOOD);
        f.role.push(0);
        f.charge.push(1);
        f.family_id.push(0);
    }
    f
}

fn series(files: usize, peaks: &[f32]) -> Vec<FileFeatures> {
    (0..files).map(|_| file(peaks)).collect()
}

#[test]
fn two_isomers_seen_in_many_files_are_two_rows() {
    let files = series(10, &[5.0, 5.06]);
    let refs: Vec<&FileFeatures> = files.iter().collect();
    assert_eq!(align(&refs, &AlignParams::default()).unwrap().len(), 1);
    let split = AlignParams {
        split_gap: Some(0.03),
        ..AlignParams::default()
    };
    assert_eq!(align(&refs, &split).unwrap().len(), 2);
}

#[test]
fn a_double_peak_in_few_files_stays_one_row() {
    let mut files = series(10, &[5.0]);
    files[0] = file(&[5.0, 5.06]);
    files[1] = file(&[5.0, 5.06]);
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let split = AlignParams {
        split_gap: Some(0.03),
        ..AlignParams::default()
    };
    assert_eq!(align(&refs, &split).unwrap().len(), 1);
}

/// Ten files of one compound whose RT jumps by 0.15 min between the fifth and the sixth.
fn drifted(second_area: f64) -> Vec<FileFeatures> {
    let mut files = series(5, &[5.0]);
    files.extend(series(5, &[5.15]));
    for f in &mut files[5..] {
        f.area[0] = second_area;
    }
    files
}

fn rows(files: &[FileFeatures], join_gap: Option<f64>) -> usize {
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let p = AlignParams {
        join_gap,
        ..AlignParams::default()
    };
    align(&refs, &p).unwrap().len()
}

#[test]
fn a_compound_cut_by_rt_drift_is_joined_to_one_row() {
    let files = drifted(1e6);
    assert_eq!(rows(&files, None), 2);
    assert_eq!(rows(&files, Some(0.3)), 1);
    assert_eq!(rows(&files, Some(0.1)), 2, "farther than join_gap");
}

#[test]
fn a_far_weaker_group_is_not_joined() {
    assert_eq!(rows(&drifted(1e4), Some(0.3)), 2);
}

#[test]
fn isomers_that_share_a_file_are_not_joined() {
    assert_eq!(rows(&series(10, &[5.0, 5.15]), Some(0.3)), 2);
}
