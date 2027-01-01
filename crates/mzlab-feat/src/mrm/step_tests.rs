//! `mrm_table` on invented mzML files: the cells of a transition a file does not have, does not cover or shows no peak for, a transition acquired twice,
//! both polarities, no area counted twice, the errors that name their file. Synthetic values only.

use super::*;
use crate::aligned::{CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA};
use crate::flow_src::Data;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};

const CAP: usize = 256 << 20;

/// A chromatogram from `from` to `to` minutes, a point every 0.6 s, with peaks (RT, height) of sigma 3 s on a small even ripple.
struct Trace<'a> {
    id: &'a str,
    q1: f64,
    q3: Option<f64>,
    span: (f64, f64),
    peaks: &'a [(f64, f64)],
}

fn srm<'a>(id: &'a str, q1: f64, q3: f64, peaks: &'a [(f64, f64)]) -> Trace<'a> {
    Trace {
        id,
        q1,
        q3: Some(q3),
        span: (0.0, 10.0),
        peaks,
    }
}

fn mzml(traces: &[Trace]) -> Vec<u8> {
    let mut w =
        MzmlWriter::with_options(Vec::new(), &Header::default(), Options::default()).unwrap();
    w.open_chromatograms(traces.len()).unwrap();
    for (index, c) in traces.iter().enumerate() {
        let n = ((c.span.1 - c.span.0) * 100.0) as usize;
        let time: Vec<f64> = (0..=n).map(|i| c.span.0 + 0.01 * i as f64).collect();
        let y = |(i, t): (usize, &f64)| {
            let g = |&(rt, h): &(f64, f64)| h * (-0.5 * ((t - rt) / 0.05).powi(2)).exp();
            20.0 + (i * 7 % 5) as f64 + c.peaks.iter().map(g).sum::<f64>()
        };
        let kind = if c.q3.is_some() {
            ChromKind::Srm
        } else {
            ChromKind::Sic
        };
        let intensity = time.iter().enumerate().map(y).collect();
        w.chromatogram(&Chromatogram {
            index,
            id: c.id.into(),
            kind,
            q1: Some(c.q1),
            q3: c.q3,
            unit: String::new(),
            time,
            intensity,
        })
        .unwrap();
    }
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

const A: &str = "SRM SIC Q1=300.1 Q3=100.1 sample=1 transition=0";
const B: &str = "SRM SIC Q1=310.2 Q3=120.3 sample=1 transition=1";

fn run(files: &[(&str, Vec<u8>)], params: &[(String, Value)]) -> Result<Tabled> {
    let mut srcs: Vec<Source> = files.iter().map(|f| (f.0, Data::Bytes(&f.1))).collect();
    mrm_table(params, &mut srcs, CAP)
}

fn table(t: &Tabled) -> Aligned {
    crate::store::read_table(&t.table).unwrap().0
}

/// (Q1, RT to 0.1 min, states) of every row.
fn rows(t: &Aligned) -> Vec<(f64, f64, Vec<u8>)> {
    let nf = t.n_files;
    (0..t.len())
        .map(|r| {
            let rt = (t.rt[r] * 10.0).round() / 10.0;
            (t.mz[r], rt, t.state[r * nf..(r + 1) * nf].to_vec())
        })
        .collect()
}

#[test]
fn a_transition_a_file_does_not_have_is_an_absent_cell() {
    let files = [
        (
            "one.mzML",
            mzml(&[
                srm(A, 300.1, 100.1, &[(3.0, 9e3)]),
                srm(B, 310.2, 120.3, &[(5.0, 8e3)]),
            ]),
        ),
        ("two.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.02, 5e3)])])),
    ];
    let made = run(&files, &[]).unwrap();
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    let t = table(&made);
    let want = vec![
        (300.1, 3.0, vec![CELL_DETECTED, CELL_DETECTED]),
        (310.2, 5.0, vec![CELL_DETECTED, CELL_ABSENT]),
    ];
    assert_eq!(rows(&t), want);
    assert_eq!(t.transition_polarity, [0, 0]);
    assert_eq!((t.area[3], t.q3.as_slice()), (0.0, &[100.1, 120.3][..]));
    assert_eq!(made, run(&files, &[]).unwrap(), "the same bytes again");
}

#[test]
fn an_rt_the_file_did_not_acquire_is_not_an_absent_peak() {
    let short = Trace {
        span: (0.0, 4.0),
        ..srm(A, 300.1, 100.1, &[(3.0, 9e3)])
    };
    let files = [
        (
            "long.mzML",
            mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e3), (7.0, 9e3)])]),
        ),
        ("short.mzML", mzml(&[short])),
    ];
    let t = table(&run(&files, &[]).unwrap());
    assert_eq!(rows(&t)[1], (300.1, 7.0, vec![CELL_DETECTED, CELL_NA]));
    assert!(t.area[3].is_nan());
    let off = [("fill".to_string(), Value::Bool(false))];
    let t = table(&run(&files, &off).unwrap());
    assert_eq!(rows(&t)[1].2, vec![CELL_DETECTED, CELL_ABSENT]);
}

#[test]
fn a_filled_cell_never_holds_the_counts_of_another_row() {
    // two rows 0.35 min apart; the second file shows only the first peak, whose tail reaches the window of the second row
    let files = [
        (
            "both.mzML",
            mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e3), (3.35, 9e3)])]),
        ),
        ("first.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e4)])])),
    ];
    let t = table(&run(&files, &[]).unwrap());
    assert_eq!(t.len(), 2, "{:?}", rows(&t));
    let (first, second) = (t.area[1], t.area[3]);
    assert_eq!(t.state[1], CELL_DETECTED);
    assert!(second < first * 0.01, "{second} beside {first}");
}

#[test]
fn a_small_peak_under_the_threshold_is_filled() {
    let files = [
        ("high.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e4)])])),
        ("low.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.0, 150.0)])])),
    ];
    let t = table(&run(&files, &[]).unwrap());
    assert_eq!(
        rows(&t),
        vec![(300.1, 3.0, vec![CELL_DETECTED, CELL_FILLED])]
    );
    assert!(t.area[1] > 0.0 && t.area[1] < t.area[0]);
}

#[test]
fn a_transition_acquired_twice_keeps_a_row_for_each_acquisition() {
    let low = "SRM SIC Q1=300.1 Q3=100.1 sample=1 transition=0 ce=20";
    let high = "SRM SIC Q1=300.1 Q3=100.1 sample=1 transition=1 ce=40";
    let file = |k: f64| {
        mzml(&[
            srm(low, 300.1, 100.1, &[(3.0, 9e3 * k)]),
            srm(high, 300.1, 100.1, &[(3.0, 3e3 * k)]),
        ])
    };
    let made = run(&[("a.mzML", file(1.0)), ("b.mzML", file(2.0))], &[]).unwrap();
    assert_eq!(made.warnings, [WARN_REPEATED]);
    let t = table(&made);
    assert_eq!(t.len(), 2, "{:?}", rows(&t));
    assert!(t.state.iter().all(|&s| s == CELL_DETECTED));
    // each row holds one acquisition: the ratio of the files is 2 in both, the two rows differ by 3
    for r in 0..2 {
        assert!((t.area[2 * r + 1] / t.area[2 * r] - 2.0).abs() < 0.05);
    }
    let ratio = t.area[0] / t.area[2];
    assert!((ratio.max(1.0 / ratio) - 3.0).abs() < 0.1, "{ratio}");
}

#[test]
fn the_polarity_splits_only_the_transitions_acquired_in_both() {
    let pos = "SRM SIC Q1=300.1 Q3=100.1 polarity=positive";
    let neg = "SRM SIC Q1=300.1 Q3=100.1 polarity=negative";
    let one = |id: &str| mzml(&[srm(id, 300.1, 100.1, &[(3.0, 9e3)])]);
    let made = run(&[("p.mzML", one(pos)), ("bare.mzML", one(A))], &[]).unwrap();
    assert_eq!(
        rows(&table(&made)),
        vec![(300.1, 3.0, vec![CELL_DETECTED; 2])]
    );
    assert_eq!(table(&made).transition_polarity, [1]);
    let made = run(&[("p.mzML", one(pos)), ("n.mzML", one(neg))], &[]).unwrap();
    assert!(made.warnings.is_empty());
    let t = table(&made);
    let mut states: Vec<_> = rows(&t).into_iter().map(|r| r.2).collect();
    assert_eq!(t.transition_polarity.len(), states.len());
    for (cells, &sign) in states.iter().zip(&t.transition_polarity) {
        assert_eq!(sign, if cells[0] == CELL_DETECTED { 1 } else { -1 });
    }
    states.sort();
    assert_eq!(
        states,
        vec![
            vec![CELL_DETECTED, CELL_ABSENT],
            vec![CELL_ABSENT, CELL_DETECTED]
        ]
    );
    let mixed = run(
        &[
            ("p.mzML", one(pos)),
            ("n.mzML", one(neg)),
            ("bare.mzML", one(A)),
        ],
        &[],
    )
    .unwrap();
    let mixed = table(&mixed);
    assert_eq!(mixed.len(), 3);
    for (row, sign) in mixed.transition_polarity.iter().enumerate() {
        assert_eq!(*sign == 0, mixed.state[mixed.cell(row, 2)] == CELL_DETECTED);
    }
    // a series in one polarity says it in its recipe
    let made = run(&[("n.mzML", one(neg))], &[]).unwrap();
    let text = String::from_utf8_lossy(&made.table).into_owned();
    assert_eq!(table(&made).transition_polarity, [-1]);
    assert_eq!(crate::recipe::polarity_text(&text), Some(-1));
}

#[test]
fn a_file_without_transitions_is_a_warning_and_a_series_without_any_an_error() {
    let sim = Trace {
        q3: None,
        ..srm("SIM SIC Q1=300.1 sample=1", 300.1, 0.0, &[(3.0, 9e3)])
    };
    let sim = mzml(&[sim]);
    let good = mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e3)])]);
    let made = run(&[("sim.mzML", sim.clone()), ("good.mzML", good)], &[]).unwrap();
    assert_eq!(made.warnings, [WARN_NO_TRANSITIONS]);
    assert_eq!(
        rows(&table(&made)),
        vec![(300.1, 3.0, vec![CELL_ABSENT, CELL_DETECTED])]
    );
    let e = run(&[("sim.mzML", sim)], &[]).err().unwrap();
    assert_eq!(e.key, "err.flow.mrm.noTransitions");
}

#[test]
fn an_error_of_one_file_names_it_and_a_small_budget_does_not() {
    let good = mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e3)])]);
    let files = [("good.mzML", good.clone()), ("bad.mzML", vec![7u8; 4000])];
    let e = run(&files, &[]).err().unwrap();
    assert_eq!(e.key, "err.file.notMzml");
    let file = e.params.iter().find(|p| p.0 == "file");
    assert_eq!(file.map(|p| p.1.as_str()), Some("bad.mzML"), "{e:?}");
    let mut srcs: Vec<Source> = vec![("good.mzML", Data::Bytes(&good))];
    let e = mrm_table(&[], &mut srcs, 1024).err().unwrap();
    assert_eq!(e.key, "error.memoryBudget");
    assert!(e.params.iter().all(|p| p.0 != "file"));
}

#[test]
fn a_file_cut_short_does_not_say_absent_for_what_was_lost() {
    let both = mzml(&[
        srm(A, 300.1, 100.1, &[(3.0, 9e3)]),
        srm(B, 310.2, 120.3, &[(5.0, 8e3)]),
    ]);
    let text = String::from_utf8_lossy(&both).into_owned();
    let second = text.rfind("<chromatogram ").unwrap() + 200;
    let files = [
        ("whole.mzML", both.clone()),
        ("cut.mzML", both[..second].to_vec()),
    ];
    let made = run(&files, &[]).unwrap();
    assert_eq!(made.warnings, [WARN_CUT]);
    let t = table(&made);
    assert_eq!(
        t.state,
        [CELL_DETECTED, CELL_DETECTED, CELL_DETECTED, CELL_NA]
    );
    assert!(t.area[3].is_nan());
}

#[test]
fn a_file_in_fractions_of_a_count_has_the_peaks_of_the_same_file_in_counts() {
    // a peak of 5000 counts and one of 40 on a ripple of 0, 1 and 2 counts
    let of = |k: f64| {
        let t: Vec<f64> = (0..1000).map(|i| f64::from(i) * 0.01).collect();
        let bell = |t: f64, c: f64, h: f64| h * (-((t - c) / 0.05).powi(2) / 2.0).exp();
        let y = t
            .iter()
            .enumerate()
            .map(|(i, &t)| (bell(t, 3.0, 5e3) + bell(t, 7.0, 40.0)).round() + (i % 3) as f64);
        let y = y.map(|v| v * k).collect();
        let (q1, q3, name) = (300.1, 100.1, String::new());
        [Srm { q1, q3, name, t, y }]
    };
    let p = MrmParams::default();
    let (counts, small) = (detect(&of(1.0), &p), detect(&of(1e-6), &p));
    assert_eq!((counts.len(), &counts.rt), (2, &small.rt));
    for (a, b) in counts.area.iter().zip(&small.area) {
        assert!((b * 1e6 / a - 1.0).abs() < 1e-6, "{a} {b}");
    }
    let min_height = 1.0;
    assert_eq!(detect(&of(1e-6), &MrmParams { min_height, ..p }).len(), 0);
}

#[test]
fn exported_rows_distinguish_products_and_scan_polarities() {
    let mass = |id: &str, key: &str| {
        id.split_whitespace()
            .find_map(|s| s.strip_prefix(key))
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    let q1 = mass(A, "Q1=");
    let (a, b) = (mass(A, "Q3="), mass(B, "Q3="));
    let ids = [(a, "positive"), (a, "negative"), (b, "positive")];
    let names = ids.map(|(q, p)| format!("SRM SIC Q1={q1} Q3={q} polarity={p}"));
    let traces = names
        .iter()
        .zip(ids)
        .map(|(id, (q, _))| srm(id, q1, q, &[(3.0, 9e3)]))
        .collect::<Vec<_>>();
    let t = table(&run(&[("mixed.mzML", mzml(&traces))], &[]).unwrap());
    let samples = crate::samples::propose(&[("mixed.mzML".into(), String::new())]);
    let ctx = crate::export::Ctx {
        table: &t,
        samples: &samples,
        view: None,
        table_sha256: "",
        polarity: 1,
    };
    let csv = crate::export::csv_full(&ctx, false);
    assert!(csv.starts_with("id,mz,q3,polarity,rt,"));
    let rows = csv
        .lines()
        .skip(1)
        .map(|s| s.split(',').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), ids.len());
    for (product, sign) in ids {
        assert!(rows.iter().any(|r| r[1].parse::<f64>() == Ok(q1)
            && r[2].parse::<f64>() == Ok(product)
            && r[3] == sign));
    }
    let sheet = crate::export::csv_semicolon(&ctx);
    assert!(sheet.contains("q3;polarity;"));
    assert!(sheet.contains(";negative;"));
    assert!(sheet.contains(";positive;"));
}

#[test]
fn a_file_the_manifest_names_by_its_dataset_is_recorded_as_that_one() {
    let files = [
        ("one.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.0, 9e3)])])),
        ("two.mzML", mzml(&[srm(A, 300.1, 100.1, &[(3.02, 5e3)])])),
    ];
    let manifest = r#"[{"name":"one.mzML","len":1,"sha256":"ab12"},{"name":"two.mzML","len":1}]"#;
    let shells = manifest_shells(manifest);
    assert_eq!(shells.len(), 2);
    assert!(shells[1].is_none());
    let mut srcs: Vec<Source> = files.iter().map(|f| (f.0, Data::Bytes(&f.1))).collect();
    let made = mrm_table_of(&[], &mut srcs, &shells, CAP).unwrap();
    let meta = String::from_utf8_lossy(&made.table);
    assert!(meta.contains(r#"{"name":"one.mzML","sha256":"ab12"}"#));
    assert!(meta.contains(&format!(
        r#"{{"name":"two.mzML","sha256":"{}"}}"#,
        mzlab_core::budget::sha256_hex(&files[1].1)
    )));
}
