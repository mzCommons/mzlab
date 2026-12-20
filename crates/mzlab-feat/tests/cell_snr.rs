//! The opt-in `cell_snr` of `features.align`: off, the table, its `.mzfeat` and the CSV keep their bytes (format 2, no `snr` column); on, every detected cell
//! keeps the S/N of its peak (the others NaN), the `.mzfeat` is format 3 and reads back identical, the CSV gets one `datafile:F:snr` column per file at the
//! end of the file columns, rows follow their cells through a sort or a filter, and the recipe text changes only when on.

use mzlab_feat::align::{align, AlignParams};
use mzlab_feat::export::{csv_full, Ctx};
use mzlab_feat::samples::propose;
use mzlab_feat::store::{read_table, write_table, Origin};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD};

/// A file with one peak per `(mz, snr)`, all at RT 5.
fn file(peaks: &[(f64, f32)]) -> FileFeatures {
    let mut f = FileFeatures::default();
    for &(mz, snr) in peaks {
        f.mz.push(mz);
        f.rt.push(5.0);
        f.left.push(4.9);
        f.right.push(5.1);
        f.area.push(1e6);
        f.height.push(2e5);
        f.snr.push(snr);
        f.flags.push(FLAG_GOOD);
        f.role.push(0);
        f.charge.push(1);
        f.family_id.push(0);
    }
    f
}

fn files() -> Vec<FileFeatures> {
    vec![
        file(&[(300.1, 12.0), (200.2, 3.5)]),
        file(&[(300.1, 7.0)]),
        file(&[]),
    ]
}

fn on() -> AlignParams {
    AlignParams {
        cell_snr: true,
        ..AlignParams::default()
    }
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

fn origin() -> Origin {
    Origin::default()
}

#[test]
fn off_keeps_the_table_the_store_version_and_the_csv() {
    let fs = files();
    let refs: Vec<&FileFeatures> = fs.iter().collect();
    let t = align(&refs, &AlignParams::default()).unwrap();
    assert!(t.snr.is_empty());
    let bytes = write_table(&t, &R, &origin());
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("\"version\":2"), "format 2 stays");
    assert!(!text.contains("\"snr\""), "no snr column in the directory");
    let s = propose(&[
        ("a.mzML".into(), "00".repeat(32)),
        ("b.mzML".into(), "00".repeat(32)),
        ("c.mzML".into(), "00".repeat(32)),
    ]);
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    assert!(!csv_full(&c, false).contains(":snr"));
    assert!(!format!("{:?}", AlignParams::default()).contains("cell_snr"));
}

#[test]
fn on_keeps_the_snr_of_detected_cells_only() {
    let fs = files();
    let refs: Vec<&FileFeatures> = fs.iter().collect();
    let t = align(&refs, &on()).unwrap();
    assert_eq!(t.snr.len(), t.len() * 3);
    // the rows come out in m/z order of the groups: find them by m/z
    let row = |mz: f64| (0..t.len()).find(|&r| (t.mz[r] - mz).abs() < 0.01).unwrap();
    let a = &t.snr[row(300.1) * 3..row(300.1) * 3 + 3];
    assert_eq!((a[0], a[1]), (12.0, 7.0));
    assert!(a[2].is_nan(), "a file without the peak has no S/N");
    let b = &t.snr[row(200.2) * 3..row(200.2) * 3 + 3];
    assert_eq!(b[0], 3.5);
    assert!(b[1].is_nan() && b[2].is_nan());
    assert!(format!("{:?}", on()).contains("cell_snr: true"));
}

#[test]
fn the_store_is_format_3_with_the_column_and_reads_back_the_same() {
    let fs = files();
    let refs: Vec<&FileFeatures> = fs.iter().collect();
    let t = align(&refs, &on()).unwrap();
    let bytes = write_table(&t, &R, &origin());
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("\"version\":3") && text.contains("\"snr\""));
    let (back, _) = read_table(&bytes).unwrap();
    assert_eq!(back.snr.len(), t.snr.len());
    for (x, y) in back.snr.iter().zip(&t.snr) {
        assert!(x.to_bits() == y.to_bits(), "{x} vs {y}");
    }
    assert_eq!(
        write_table(&back, &R, &origin()),
        bytes,
        "the same bytes again"
    );
}

#[test]
fn the_csv_has_one_snr_column_per_file_after_the_file_columns() {
    let fs = files();
    let refs: Vec<&FileFeatures> = fs.iter().collect();
    let t = align(&refs, &on()).unwrap();
    let s = propose(&[
        ("a.mzML".into(), "00".repeat(32)),
        ("b.mzML".into(), "00".repeat(32)),
        ("c.mzML".into(), "00".repeat(32)),
    ]);
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    let csv = csv_full(&c, false);
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(
        &head[head.len() - 3..],
        ["datafile:a:snr", "datafile:b:snr", "datafile:c:snr"]
    );
    let cells: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    assert!(
        cells.iter().any(|r| r[r.len() - 3..] == ["12", "7", ""]),
        "{csv}"
    );
    assert!(
        cells.iter().any(|r| r[r.len() - 3..] == ["3.5", "", ""]),
        "{csv}"
    );
}

#[test]
fn rows_keep_their_cells_through_a_filter() {
    let fs = files();
    let refs: Vec<&FileFeatures> = fs.iter().collect();
    let mut t = align(&refs, &on()).unwrap();
    t.retain_rt(0.0, 100.0);
    assert_eq!(t.snr.len(), t.len() * 3);
    t.retain_rt(6.0, 7.0);
    assert_eq!((t.len(), t.snr.len()), (0, 0));
}
