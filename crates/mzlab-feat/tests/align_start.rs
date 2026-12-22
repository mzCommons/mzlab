//! The drift correction can put a peak of the dead volume before the injection: the row of the aligned table starts at 0 and the union reads it.

use mzlab_feat::align::{align, AlignParams};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD};
use mzlab_feat::union::{series_csv, union_text};

fn file(rt: f32) -> FileFeatures {
    let mut f = FileFeatures::default();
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
    f
}

#[test]
fn a_row_never_starts_before_the_injection() {
    let files = [file(-0.02), file(-0.01)];
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let t = align(&refs, &AlignParams::default()).unwrap();
    assert_eq!(t.rt, [0.0]);
}

#[test]
fn a_table_saved_with_a_negative_time_still_joins_a_union() {
    let (a, b) = (file(1.0), file(1.01));
    let mut t = align(&[&a, &b], &AlignParams::default()).unwrap();
    t.rt[0] = -0.0147;
    let origin = Origin {
        inputs: (0..2)
            .map(|k| (format!("c{k}.mzML"), "00".repeat(32)))
            .collect(),
        ..Origin::default()
    };
    let bytes = write_table(&t, &Recipe::default(), &origin);
    let csv = series_csv(&bytes).unwrap();
    assert!(
        csv.lines()
            .nth(1)
            .is_some_and(|l| l.starts_with("1,300.1,0,")),
        "{csv}"
    );
    assert!(union_text(&[], &[("a.mzfeat".into(), bytes)]).is_ok());
}
