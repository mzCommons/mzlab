//! The opt-in QC RSD columns of the CSV full: off, the bytes are the ones without them; on, the values equal the CV the filter `qc_cv_max` computes on the
//! same row, `qc_rsd_norm` exists only with a normalisation, and a row with fewer than two QC peaks has empty cells.

use mzlab_feat::export::{csv_full, csv_full_cols_to, Ctx};
use mzlab_feat::filters_blank::qc_cv_percent;
use mzlab_feat::norm::Method;
use mzlab_feat::qc_rsd::cv_percent;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::view;

// files: blank, three QC, one sample
const ROWS: [[f64; 5]; 3] = [
    [0.0, 100.0, 110.0, 90.0, 500.0],
    [0.0, 400.0, 0.0, 0.0, 300.0],
    [0.0, 10.0, 20.0, 30.0, 40.0],
];

fn table() -> Aligned {
    let mut t = Aligned::with_capacity(5, ROWS.len());
    for (i, areas) in ROWS.iter().enumerate() {
        t.mz.push(200.0 + 50.0 * i as f64);
        t.rt.push(5.0 + i as f64);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 2.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t
}

fn samples() -> Vec<Sample> {
    let f: Vec<(String, String)> = ["blank", "qc1", "qc2", "qc3", "s1"]
        .iter()
        .map(|n| (format!("{n}.mzML"), "00".repeat(32)))
        .collect();
    let mut s = propose(&f);
    for (i, k) in ["blank", "qc", "qc", "qc", "sample"].iter().enumerate() {
        s[i].kind = (*k).to_string();
    }
    s
}

fn cols(c: &Ctx) -> String {
    let mut out = String::new();
    csv_full_cols_to(c, false, false, (false, true), &mut |p| out.push_str(p));
    out
}

#[test]
fn the_columns_equal_the_filter_cv_and_off_keeps_the_bytes() {
    let (t, s) = (table(), samples());
    let v = view::build(&t, &s, &Method::None, &[]).unwrap();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: Some(&v),
        table_sha256: "ab",
        polarity: 1,
    };
    let (off, on) = (csv_full(&c, false), cols(&c));
    let (off, on): (Vec<&str>, Vec<&str>) = (off.lines().collect(), on.lines().collect());
    assert_eq!(off.len(), on.len());
    assert_eq!(on[0], format!("{},qc_rsd_area,qc_rsd_height,qc_n", off[0]));
    let want = cv_percent(&[100.0, 110.0, 90.0]).unwrap();
    assert!((want - qc_cv_percent(&t, 0, &[1, 2, 3]).unwrap()).abs() < 1e-9);
    let cells: Vec<&str> = on[1].rsplitn(4, ',').collect();
    assert_eq!(cells[0], "3");
    let area: f64 = cells[2].parse().unwrap();
    assert!((area - want).abs() < 1e-6 * want, "{area} vs {want}");
    // the height is half of the area everywhere, so the RSD is the same
    let height: f64 = cells[1].parse().unwrap();
    assert!((height - want).abs() < 1e-5 * want);
    // one QC peak: the cells stay empty and the count is 1
    assert!(on[2].ends_with(",,,1"), "{}", on[2]);
}

#[test]
fn the_norm_column_exists_only_with_a_normalisation() {
    let (t, s) = (table(), samples());
    let v = view::build(&t, &s, &Method::Sum, &[]).unwrap();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: Some(&v),
        table_sha256: "ab",
        polarity: 1,
    };
    let on = cols(&c);
    assert!(
        on.lines()
            .next()
            .unwrap()
            .ends_with(",qc_rsd_area,qc_rsd_height,qc_rsd_norm,qc_n"),
        "{on}"
    );
}

#[test]
fn the_sheet_rows_carry_the_same_columns_and_the_plain_sheet_is_unchanged() {
    let (t, s) = (table(), samples());
    let v = view::build(&t, &s, &Method::None, &[]).unwrap();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: Some(&v),
        table_sha256: "ab",
        polarity: 1,
    };
    let (mut plain, mut with) = (String::new(), String::new());
    mzlab_feat::export::xlsx_rows_to(&c, &mut |p| plain.push_str(p));
    mzlab_feat::export::xlsx_rows_qc_to(&c, &mut |p| with.push_str(p));
    assert!(!plain.contains("qc_rsd"));
    assert!(
        with.contains(r#""qc_rsd_area","qc_rsd_height","qc_n"]"#),
        "{with}"
    );
    let want = cv_percent(&[100.0, 110.0, 90.0]).unwrap();
    assert!(with.contains(&format!("{want}")), "{with}");
}

#[test]
fn filled_qc_evidence_counts_only_measured_contributors_by_export_id() {
    use mzlab_feat::table::{CELL_FILLED, CELL_TARGETED};
    let (mut t, mut s) = (table(), samples());
    t.state[1] = CELL_FILLED;
    t.state[2] = CELL_TARGETED;
    t.state[4] = CELL_FILLED; // sample
    t.state[6] = CELL_FILLED; // filtered row
    t.state[11] = CELL_FILLED;
    t.state[12] = CELL_FILLED;
    t.area[12] = 0.0;
    let raw = t.area.clone();
    let mut v = view::build(&t, &s, &Method::None, &[]).unwrap();
    v.rows = vec![2, 0];
    let evidence = |samples: &[Sample], view: Option<&view::View>| {
        let json = mzlab_feat::qc::to_json(&t, samples, view);
        mzlab_core::json::parse(json.as_bytes())
            .unwrap()
            .get("filled_qc")
            .unwrap()
            .clone()
    };
    let got = evidence(&s, Some(&v));
    assert_eq!(got.arr().len(), 2);
    for (row, id, n) in [(0, 3.0, 2.0), (1, 1.0, 3.0)] {
        let item = got.at(row).unwrap();
        assert_eq!(item.get("id").unwrap().f64(), Some(id));
        assert_eq!(item.get("qc_n").unwrap().f64(), Some(n));
        assert_eq!(item.get("filled").unwrap().f64(), Some(1.0));
    }
    assert_eq!(evidence(&s, None).arr().len(), 3);
    s[1].kind = "sample".into();
    assert!(evidence(&s, None).arr().is_empty());
    for sample in &mut s {
        sample.kind = "sample".into();
    }
    assert!(evidence(&s, None).arr().is_empty());
    assert_eq!(t.area, raw);
}

#[test]
fn the_sheet_rows_of_the_page_keep_the_family_size_of_each_row() {
    let (mut t, s) = (table(), samples());
    // one family of three ions, then two of one
    t.member_start = vec![0, 3, 4, 5];
    t.member_mz = vec![200.0, 201.0, 222.0, 250.0, 300.0];
    t.member_rt = vec![5.0; 5];
    t.member_role = vec![0; 5];
    let v = view::build(&t, &s, &Method::None, &[]).unwrap();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: Some(&v),
        table_sha256: "ab",
        polarity: 1,
    };
    let mut with = String::new();
    mzlab_feat::export::xlsx_rows_qc_to(&c, &mut |p| with.push_str(p));
    let doc = mzlab_core::json::parse(with.as_bytes()).unwrap();
    let rows = doc
        .get("hojas")
        .unwrap()
        .at(0)
        .unwrap()
        .get("filas")
        .unwrap();
    let head = rows.at(0).unwrap().arr();
    let at = head.iter().position(|h| h.str() == Some("family_size"));
    let at = at.unwrap_or_else(|| panic!("no family_size in {with}"));
    let sizes: Vec<f64> = (rows.arr().iter().skip(1))
        .map(|r| r.at(at).unwrap().f64().unwrap())
        .collect();
    assert_eq!(sizes, [3.0, 1.0, 1.0]);
}
