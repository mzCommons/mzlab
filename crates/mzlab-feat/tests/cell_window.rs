//! The opt-in `cell_window` of `features.align`: off, the table and its `.mzfeat` hold no window column; on, every detected cell keeps the window its area
//! was integrated over (not the mean of the row), it follows the rows through a permutation, is read back from the `.mzfeat` and `row/2` gives it.

use mzlab_feat::align::{align, AlignParams};
use mzlab_feat::row::row;
use mzlab_feat::samples::propose;
use mzlab_feat::store::{read_table, write_table, Origin};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD};

/// A file with one peak at m/z 300.1, RT 5, integrated from `left` to `right`; none for `None`.
fn file(edges: Option<(f32, f32)>) -> FileFeatures {
    let mut f = FileFeatures::default();
    if let Some((left, right)) = edges {
        f.mz.push(300.1);
        f.rt.push(5.0);
        f.left.push(left);
        f.right.push(right);
        f.area.push(1e6);
        f.height.push(2e5);
        f.snr.push(10.0);
        f.flags.push(FLAG_GOOD);
        f.role.push(0);
        f.charge.push(1);
        f.family_id.push(0);
    }
    f
}

struct R;
impl mzlab_feat::store::RecipeTexts for R {
    fn file_text(&self) -> String {
        "f".into()
    }
    fn table_text(&self) -> String {
        "t".into()
    }
}

#[test]
fn every_file_keeps_its_own_window() {
    let files = [
        file(Some((4.875, 5.25))),
        file(Some((4.9375, 5.0625))),
        file(None),
    ];
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let off = align(&refs, &AlignParams::default()).unwrap();
    assert!(off.left.is_empty());
    assert_eq!(off.window_of(0, 0), None);
    let on = AlignParams {
        cell_window: true,
        ..AlignParams::default()
    };
    let t = align(&refs, &on).unwrap();
    assert_eq!(t.window_of(0, 0), Some((4.875, 5.25)));
    assert_eq!(t.window_of(0, 1), Some((4.9375, 5.0625)));
    assert_eq!(t.window_of(0, 2), None);

    let samples = propose(&["a.mzML", "b.mzML", "c.mzML"].map(|n| (n.into(), "00".repeat(32))));
    let text = row(&t, &samples, t.id(0)).unwrap();
    assert!(
        text.contains("\"rt_lo\":4.875,\"rt_hi\":5.25,\"state\""),
        "{text}"
    );
    assert!(
        text.contains("\"rt_lo\":null,\"rt_hi\":null,\"state\":\"absent\""),
        "{text}"
    );

    let bytes = write_table(&t, &R, &Origin::default());
    let back = read_table(&bytes).unwrap().0;
    assert_eq!(back.window_of(0, 1), t.window_of(0, 1));
}
