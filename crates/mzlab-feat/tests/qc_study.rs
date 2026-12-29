//! A synthetic study of two batches with a known drift, blanks and gaps (invented numbers): the correction brings the samples back to their true ratios, says
//! which measured cells it left alone and why, is refused without enough QC files, and `qc/2` traces the peaks of the blanks. The table never changes.

use mzlab_core::design::{self, Batch, Design};
use mzlab_core::json::{parse, Value};
use mzlab_core::samples as sheet;
use mzlab_feat::flow_drift::drift_text;
use mzlab_feat::norm::Method;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use mzlab_feat::{qc, view};

/// One batch: a blank before the first QC and one after the last, five QC, four samples.
const KINDS: [&str; 11] = [
    "blank", "qc", "sample", "qc", "sample", "qc", "sample", "qc", "sample", "qc", "blank",
];
const N: usize = 22;
/// True area of a sample over the one of the QC.
const TRUTH: [f64; 4] = [0.5, 1.0, 2.0, 4.0];

fn kind(k: usize) -> &'static str {
    KINDS[k % 11]
}

/// Response of the instrument at file `k`: it falls in the first batch, starts higher and rises in the second.
fn response(k: usize) -> f64 {
    let i = (k % 11) as f64;
    if k < 11 {
        1.0 - 0.04 * i
    } else {
        1.5 + 0.06 * i
    }
}

fn truth(k: usize) -> f64 {
    match kind(k) {
        "qc" => 1.0,
        "sample" => TRUTH[(k % 11) / 2 - 1],
        _ => 0.0,
    }
}

fn rows() -> Vec<Vec<f64>> {
    let clean: Vec<f64> = (0..N).map(|k| 1000.0 * truth(k) * response(k)).collect();
    // row 2: only two QC peaks in the second batch
    let mut few = clean.clone();
    for k in [16, 18, 20] {
        few[k] = 0.0;
    }
    // row 3: the last QC peak of the first batch is missing
    let mut short = clean.clone();
    short[9] = 0.0;
    // row 4: no peak anywhere; row 5: a line through these QC areas of the first batch falls below zero
    let mut steep = clean.clone();
    for (k, a) in [(1, 100.0), (3, 1.0), (5, 1.0), (7, 1.0), (9, 1.0)] {
        steep[k] = a;
    }
    // row 6: 2 % of the last QC of the first batch is left in the blank after it
    let mut carried = clean.clone();
    carried[10] = carried[9] * 0.02;
    vec![clean, few, short, vec![0.0; N], steep, carried]
}

fn ident(k: usize) -> (String, String) {
    (format!("f{k}.mzML"), format!("{k:02x}").repeat(32))
}

fn table() -> Aligned {
    let rows = rows();
    let mut t = Aligned::with_capacity(N, rows.len());
    for (r, row) in rows.iter().enumerate() {
        t.mz.push(200.0 + r as f64);
        t.rt.push(5.0);
        for &a in row {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t
}

fn bytes(t: &Aligned) -> Vec<u8> {
    let origin = Origin {
        inputs: (0..N).map(ident).collect(),
        ..Origin::default()
    };
    write_table(t, &Recipe::default(), &origin)
}

/// The sheet and the batches; `lost` is a QC file entered as a sample.
fn study(lost: Option<usize>) -> (Vec<u8>, Vec<u8>) {
    let files: Vec<sheet::Sample> = (0..N)
        .map(|k| {
            let (name, sha) = ident(k);
            let mut s = sheet::Sample::new(&name, &sha, k as u32 + 1);
            s.kind = if lost == Some(k) { "sample" } else { kind(k) }.to_string();
            s
        })
        .collect();
    let batches = (0..N)
        .map(|k| Batch {
            file: ident(k).0,
            sha256: ident(k).1,
            batch: if k < 11 { "A" } else { "B" }.to_string(),
        })
        .collect();
    let d = Design {
        conditions: Vec::new(),
        reference: None,
        comparisons: Vec::new(),
        factors: Vec::new(),
        batches,
    };
    (
        sheet::to_json(&files).into_bytes(),
        design::to_json(&d).into_bytes(),
    )
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::f64).unwrap()
}

#[test]
fn the_known_drift_goes_and_the_cells_left_alone_have_a_reason() {
    let raw = bytes(&table());
    let (samples, design) = study(None);
    let doc = parse(drift_text(&[], &raw, &samples, &design).unwrap().as_bytes()).unwrap();
    assert_eq!(raw, bytes(&table()), "the measured areas are not written");
    let list = |k: &str| doc.get(k).unwrap().arr();
    assert!(list("cv_before")[0].f64().unwrap() > 20.0);
    assert!(list("cv_after")[0].f64().unwrap() < 1e-9);
    // a feature without peaks has no CV, and one whose QC lack a factor has none after
    assert!(list("cv_before")[3].is_null() && list("cv_after")[3].is_null());
    assert!(list("cv_after")[1].is_null() && list("cv_after")[4].is_null());

    // the corrected samples have their true ratio to the corrected QC, across the two batches
    let factor = list("factor")[0].arr();
    let areas = &rows()[0];
    let corrected = |k: usize| areas[k] * factor[k].f64().unwrap();
    for k in (0..N).filter(|&k| kind(k) == "sample") {
        let ratio = corrected(k) / corrected(1);
        assert!((ratio - truth(k)).abs() < 1e-9, "file {k}: {ratio}");
    }

    let got: Vec<(f64, &str, f64, f64, &str)> = list("uncorrected")
        .iter()
        .map(|u| {
            let text = |k: &str| u.get(k).and_then(Value::str).unwrap();
            (
                num(u, "id"),
                text("batch"),
                num(u, "qc_n"),
                num(u, "files"),
                text("reason"),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (2.0, "B", 2.0, 6.0, "too_few_qc"),
            (3.0, "A", 4.0, 1.0, "outside_qc"),
            (5.0, "A", 5.0, 2.0, "curve_not_positive"),
        ]
    );
}

#[test]
fn a_batch_with_four_qc_files_is_not_corrected() {
    let (samples, design) = study(Some(5));
    let e = drift_text(&[], &bytes(&table()), &samples, &design).unwrap_err();
    assert_eq!(e.key, "error.drift.tooFewQc");
}

fn columns() -> Vec<Sample> {
    let mut s = propose(&(0..N).map(ident).collect::<Vec<_>>());
    for (k, s) in s.iter_mut().enumerate() {
        s.kind = kind(k).into();
        s.order = k as u32 + 1;
    }
    s
}

fn blank_peaks(t: &Aligned, s: &[Sample], v: Option<&view::View>) -> Vec<Value> {
    let doc = parse(qc::to_json(t, s, v).as_bytes()).unwrap();
    doc.get("blank_peaks").unwrap().arr().to_vec()
}

#[test]
fn a_blank_peak_names_the_injection_before_it() {
    let (mut t, mut s) = (table(), columns());
    let got = blank_peaks(&t, &s, None);
    assert_eq!(got.len(), 1);
    let b = &got[0];
    for (key, want) in [
        ("id", 6.0),
        ("blank_n", 1.0),
        ("column", 10.0),
        ("position", 1.0),
        ("previous_column", 9.0),
        ("carryover_pct", 2.0),
    ] {
        assert_eq!(num(b, key), want, "{key}");
    }
    assert_eq!(b.get("filled").unwrap().bool(), Some(false));
    assert_eq!(num(b, "previous_area"), t.area[5 * N + 9]);

    // the second blank in a row is the higher one: same injection before it, position 2
    t.area[5 * N + 11] = t.area[5 * N + 9] * 0.05;
    t.state[5 * N + 11] = CELL_FILLED;
    let b = &blank_peaks(&t, &s, None)[0];
    assert_eq!((num(b, "blank_n"), num(b, "position")), (2.0, 2.0));
    assert_eq!((num(b, "column"), num(b, "carryover_pct")), (11.0, 5.0));
    assert_eq!(b.get("filled").unwrap().bool(), Some(true));

    // no peak before the blank, then nothing injected before it: no percentage
    t.area[5 * N + 9] = 0.0;
    let b = &blank_peaks(&t, &s, None)[0];
    assert!(b.get("carryover_pct").unwrap().is_null());
    for (k, s) in s.iter_mut().enumerate() {
        s.order = if k == 11 { 1 } else { k as u32 + 2 };
    }
    let b = &blank_peaks(&t, &s, None)[0];
    assert_eq!((num(b, "column"), num(b, "position")), (11.0, 1.0));
    for key in ["previous_column", "previous_area", "carryover_pct"] {
        assert!(b.get(key).unwrap().is_null(), "{key}");
    }

    // the order of the run is not known: the blank peak is listed, with no injection before it
    let mut unknown = s.clone();
    unknown.iter_mut().for_each(|s| s.order = 0);
    let b = &blank_peaks(&t, &unknown, None)[0];
    assert_eq!((num(b, "blank_n"), num(b, "position")), (2.0, 0.0));
    assert!(b.get("previous_column").unwrap().is_null());

    // only the rows of the view; nothing without blanks
    let mut v = view::build(&t, &s, &Method::None, &[]).unwrap();
    v.rows = vec![0, 1];
    assert!(blank_peaks(&t, &s, Some(&v)).is_empty());
    s.iter_mut().for_each(|s| s.kind = "sample".into());
    assert!(blank_peaks(&t, &s, None).is_empty());
}
