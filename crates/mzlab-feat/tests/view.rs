//! Normalisation, filters and the view of a table: factors per file, rows rejected by the first rule that fails, the parameters in JSON and back,
//! the same view for the same inputs.

use mzlab_core::json::parse;
use mzlab_feat::filters::{self, Rule};
use mzlab_feat::norm::{self, Method, Reference};
use mzlab_feat::samples::propose;
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use mzlab_feat::view;

const NAMES: [&str; 4] = ["blank.mzML", "s_t0.mzML", "s_t10.mzML", "s_t20.mzML"];

/// Rows (mz, rt, areas of the four files; 0 = absent): a standard, a product, a contaminant that is in the blank, and noise seen once.
fn table() -> Aligned {
    let rows: [(f64, f64, [f64; 4]); 4] = [
        (200.0, 5.0, [1e6, 1e6, 2e6, 4e6]),
        (250.1, 6.0, [0.0, 0.0, 5e5, 9e5]),
        (300.2, 7.0, [8e5, 9e5, 8e5, 9e5]),
        (350.3, 8.0, [0.0, 0.0, 0.0, 1e3]),
    ];
    let mut t = Aligned::with_capacity(4, rows.len());
    for (mz, rt, areas) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t
}

fn samples() -> Vec<mzlab_feat::samples::Sample> {
    let files: Vec<(String, String)> = NAMES.iter().map(|n| (n.to_string(), "00".repeat(32))).collect();
    propose(&files)
}

#[test]
fn factors_scale_each_file_to_the_target() {
    let (t, s) = (table(), samples());
    assert_eq!(norm::factors(&t, &s, &Method::None).unwrap(), vec![1.0; 4]);
    let sum = norm::factors(&t, &s, &Method::Sum).unwrap();
    // the target is the mean total of the files that decide (not the blank): after the scale they have it
    let total = |k: usize| (0..t.len()).filter_map(|r| norm::normalised(&t, &sum, r, k)).sum::<f64>();
    assert!((total(1) - total(2)).abs() < 1e-6 && (total(2) - total(3)).abs() < 1e-6);
    let med = norm::factors(&t, &s, &Method::Median).unwrap();
    assert!(med.iter().all(|f| f.is_finite() && *f > 0.0));
}

#[test]
fn the_standard_is_a_row_or_the_nearest_ion() {
    let (t, s) = (table(), samples());
    let by_id = norm::factors(&t, &s, &Method::Istd(Reference::Id(3))).unwrap();
    let near = Reference::Nearest { mz: 300.2001, rt: 7.05, ppm: 5.0, rt_tol: 0.2 };
    assert_eq!(by_id, norm::factors(&t, &s, &Method::Istd(near)).unwrap());
    // the standard is the same in the files that decide, so their normalised area is the same
    assert!((norm::normalised(&t, &by_id, 2, 1).unwrap() - norm::normalised(&t, &by_id, 2, 3).unwrap()).abs() < 1e-6);
    // a standard that does not exist is refused, and so is one that is not found in a file: NaN, not a guess
    assert!(norm::factors(&t, &s, &Method::Istd(Reference::Id(99))).is_err());
    let missing = norm::factors(&t, &s, &Method::Istd(Reference::Id(2))).unwrap();
    assert!(missing[0].is_nan() && missing[1].is_nan() && missing[2].is_finite());
}

#[test]
fn a_row_is_rejected_by_the_first_rule_it_fails() {
    let (t, s) = (table(), samples());
    let rules = [Rule::MinDetected(2), Rule::Blank(3.0), Rule::MinArea(1e5)];
    let why = filters::apply(&t, &s, &rules).unwrap();
    // 1: kept; 2: in only two files, kept; 3: a contaminant (as high in the samples as in the blank), rejected by the blank rule; 4: once
    assert_eq!(why, vec![0, 0, 2, 1]);
    let v = view::build(&t, &s, &Method::Sum, &rules).unwrap();
    assert_eq!(v.rows, vec![0, 1]);
    assert_eq!(v.area(&t, 1, 0), None, "the blank has no peak there");
    assert!(v.area(&t, 0, 2).is_some());
    assert!(v.counts_json().contains("\"kept\":2") && v.counts_json().starts_with("{\"rows\":4"));
}

#[test]
fn a_rule_that_cannot_be_read_is_an_error() {
    let (t, mut s) = (table(), samples());
    assert!(filters::apply(&t, &s, &[Rule::Ms2]).is_err(), "no summaries in a table made by hand");
    s[0].kind = "sample".into();
    assert!(filters::apply(&t, &s, &[Rule::Blank(3.0)]).is_err(), "no blank");
    assert!(filters::apply(&t, &s[..3], &[]).is_err(), "samples and files do not match");
}

#[test]
fn filled_cells_count_as_measured_and_the_spec_round_trips() {
    let (mut t, s) = (table(), samples());
    t.state[3 + 3] = CELL_FILLED; // row 2, file 3
    assert!(norm::measured(&t, 1, 3).is_some());
    let rules = vec![Rule::Mz(100.0, 300.1), Rule::Rt(4.0, 7.5), Rule::MinHeight(1.0)];
    let v = view::build(&t, &s, &Method::Median, &rules).unwrap();
    let again = view::from_spec(&t, &s, v.spec_json().as_bytes()).unwrap();
    assert_eq!(v, again);
    assert_eq!(v.digest(&t), again.digest(&t));
    let other = view::build(&t, &s, &Method::Sum, &rules).unwrap();
    assert_ne!(v.digest(&t), other.digest(&t));
    assert!(parse(v.spec_json().as_bytes()).is_ok());
    assert!(view::from_spec(&t, &s, br#"{"filter":[{"rule":"inventata"}]}"#).is_err());
    assert_eq!(view::from_spec(&t, &s, b"{}").unwrap().rows.len(), 4);
}

#[test]
fn qc_and_report_hold_only_numbers() {
    use mzlab_feat::{qc, report};
    let (t, mut s) = (table(), samples());
    // two replicates of one condition: the files 2 and 3 share the type, time and concentration
    s[2].time_min = Some(10.0);
    s[3].time_min = Some(10.0);
    let files = qc::per_file(&t);
    assert_eq!((files[0].detected, files[0].absent), (2, 2));
    assert!((files[3].total - (4e6 + 9e5 + 9e5 + 1e3)).abs() < 1e-6);
    let g = qc::groups(&t, &s, None);
    assert_eq!(g.len(), 1);
    // the rows with a peak in both: 1, 2 and 3; their cv with the sample SD (n - 1): 0.471.., 0.404.., 0.083..
    assert_eq!(g[0].rows, 3);
    assert!((g[0].cv_median - 0.404_061_017_820_884_3).abs() < 1e-12, "{}", g[0].cv_median);
    let v = view::build(&t, &s, &Method::Istd(Reference::Id(3)), &[Rule::MinDetected(2)]).unwrap();
    let sd = qc::standard_cv(&t, &s, &v.method, 1).unwrap();
    assert!(sd > 0.0 && sd < 0.1);
    let doc = report::to_json(&t, &s, Some(&v), &"ab".repeat(32));
    let d = parse(doc.as_bytes()).unwrap();
    assert_eq!(d.get("schema").and_then(|x| x.str()), Some("report/2"));
    assert_eq!(d.get("rows").and_then(|x| x.f64()), Some(4.0));
    assert_eq!(d.get("cells").unwrap().get("detected").and_then(|x| x.f64()), Some(11.0));
    assert_eq!(doc, report::to_json(&t, &s, Some(&v), &"ab".repeat(32)));
    assert!(report::to_json(&t, &s, None, "x").contains("\"view\":null"));
    assert!(report::header_lines(&t, &s, Some(&v), "x").iter().all(|l| l.starts_with("# ")));
}

/// Two levels with the same number in another unit are no replicates of each other.
#[test]
fn replicates_share_the_unit() {
    use mzlab_feat::qc;
    let (t, mut s) = (table(), samples());
    for x in &mut s[2..4] {
        x.time_min = Some(10.0);
        x.conc = Some(1.0);
        x.unit = Some("ppb".into());
    }
    assert_eq!(qc::groups(&t, &s, None).len(), 1);
    s[3].unit = Some("ppm".into());
    assert!(qc::groups(&t, &s, None).is_empty());
}

/// Factors worked out apart from the Rust code with numpy (sum: mean of the totals of the files that decide over the total of each file; median and
/// internal standard: median of the statistics of the files that decide over the statistic of each file), on the areas of `table()`.
#[test]
fn factors_agree_with_the_numpy_reference_within_1e_9() {
    let (t, s) = (table(), samples());
    let cases = [
        (Method::Sum, [2.0372222222222223, 1.93, 1.1112121212121213, 0.6321323909670746]),
        (Method::Median, [1.0, 0.9473684210526315, 1.125, 1.0]),
        (Method::Istd(Reference::Id(3)), [1.125, 1.0, 1.125, 1.0]),
    ];
    for (m, want) in cases {
        let got = norm::factors(&t, &s, &m).unwrap();
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-9, "{m:?}: {g} against {w}");
        }
    }
}

/// The share of the rows with a peak in a blank, the rows each rule rejected and the absence of M+1/M without summaries of the rows.
#[test]
fn qc_json_has_the_blank_share_the_rejections_and_no_isotope_ratio_without_summaries() {
    use mzlab_feat::qc;
    let (t, s) = (table(), samples());
    assert_eq!(qc::blank_share(&t, &s, None), (1, 4, 2));
    assert!(qc::isotope_ratio(&t, None).is_none());
    let v = view::build(&t, &s, &Method::None, &[Rule::MinDetected(2)]).unwrap();
    let j = parse(qc::to_json(&t, &s, Some(&v)).as_bytes()).unwrap();
    assert_eq!(j.get("blanks").and_then(|b| b.get("rows_with_peak")).and_then(|x| x.f64()), Some(qc::blank_share(&t, &s, Some(&v)).2 as f64));
    let sc = j.get("discarded").unwrap().arr();
    assert_eq!(sc.len(), 1);
    assert_eq!(sc[0].get("rule").and_then(|x| x.str()), Some("min_detected"));
    assert!(j.get("m1_over_m").unwrap().is_null());
}

#[test]
fn replicate_cv_uses_the_sample_sd_and_the_population_sd_stays_selectable() {
    use mzlab_feat::qc;
    let (t, mut s) = (table(), samples());
    s[2].time_min = Some(10.0);
    s[3].time_min = Some(10.0);
    // row 1 areas 2e6 and 4e6: mean 3e6, SD n-1 = 1.414e6 (0.4714), SD n = 1e6 (0.3333); the median row is row 2 (5e5, 9e5)
    let spec = |extra: &str| format!("{{\"filter\":[]{extra}}}");
    let new = view::from_spec(&t, &s, spec("").as_bytes()).unwrap();
    let old = view::from_spec(&t, &s, spec(",\"cv_ddof\":0").as_bytes()).unwrap();
    let (gn, go) = (qc::groups(&t, &s, Some(&new)), qc::groups(&t, &s, Some(&old)));
    assert!((gn[0].cv_median - 0.404_061_017_820_884_3).abs() < 1e-12);
    assert!((go[0].cv_median - 0.285_714_285_714_285_7).abs() < 1e-12, "{}", go[0].cv_median);
    // the ratio of the two is sqrt(n / (n - 1)) = sqrt(2) for two replicates
    assert!((gn[0].cv_median / go[0].cv_median - 2f64.sqrt()).abs() < 1e-12);
}

#[test]
fn cv_ddof_round_trips_changes_the_digest_is_written_in_qc_and_rejects_other_values() {
    use mzlab_feat::qc;
    let (t, s) = (table(), samples());
    let new = view::from_spec(&t, &s, b"{\"filter\":[]}").unwrap();
    let old = view::from_spec(&t, &s, b"{\"filter\":[],\"cv_ddof\":0}").unwrap();
    assert!(!new.spec_json().contains("cv_ddof"), "default keeps the spec and the digest of existing views");
    assert!(old.spec_json().contains("\"cv_ddof\":0"));
    let back = view::from_spec(&t, &s, old.spec_json().as_bytes()).unwrap();
    assert_eq!(back.cv_ddof, 0);
    assert_ne!(new.digest(&t), old.digest(&t));
    assert_eq!(old.digest(&t), back.digest(&t));
    let q = |v: Option<&view::View>| parse(qc::to_json(&t, &s, v).as_bytes()).unwrap().get("cv_ddof").and_then(|x| x.f64());
    assert_eq!((q(None), q(Some(&new)), q(Some(&old))), (Some(1.0), Some(1.0), Some(0.0)));
    for bad in ["2", "-1", "0.5", "true", "\"0\""] {
        let spec = format!("{{\"filter\":[],\"cv_ddof\":{bad}}}");
        assert!(view::from_spec(&t, &s, spec.as_bytes()).is_err(), "{bad}");
    }
}

/// A spec saved with the Italian keys is refused with a clear error; its filters are never dropped silently.
#[test]
fn a_spec_with_the_old_italian_keys_is_refused() {
    let (t, s) = (table(), samples());
    for old in [r#"{"filtra":[]}"#, r#"{"normalizza":{"metodo":"nessuna"}}"#, r#"{"etichette":{}}"#] {
        let e = view::from_spec(&t, &s, old.as_bytes()).unwrap_err();
        assert_eq!(e.key, "error.viewSpecOld", "{old}");
    }
}

#[test]
fn the_order_of_evidence_puts_the_rows_of_one_file_last_and_loses_none() {
    let (mut t, s) = (table(), samples());
    let of = |t: &Aligned, spec: &str| view::from_spec(t, &s, spec.as_bytes()).unwrap();
    // the noise seen once becomes the highest row of all: it still goes last
    let last = t.len() * t.n_files - 1;
    t.height[last] = 9e9;
    t.height[2 * t.n_files] = 2e5;
    let v = of(&t, r#"{"order":"evidence"}"#);
    assert_eq!(v.rows, vec![0, 2, 1, 3]);
    assert_eq!(v.spec_json(), of(&t, &v.spec_json()).spec_json());
    // a filled cell is not a detection
    t.state[t.n_files + 2] = CELL_FILLED;
    assert_eq!(of(&t, r#"{"order":"evidence"}"#).rows, vec![0, 2, 3, 1]);
    // the default is the order of the table, with the text and the digest it always had
    let plain = of(&t, "{}");
    assert_eq!(plain.rows, vec![0, 1, 2, 3]);
    assert!(!plain.spec_json().contains("order"));
    assert_eq!(plain, of(&t, r#"{"order":"table"}"#));
    assert!(view::from_spec(&t, &s, br#"{"order":"best"}"#).is_err());
}

#[test]
fn a_table_of_one_file_keeps_its_order() {
    let mut t = Aligned::with_capacity(1, 3);
    for (mz, h) in [(100.0, 1.0f32), (200.0, 9.0), (300.0, 5.0)] {
        t.mz.push(mz);
        t.rt.push(1.0);
        t.area.push(f64::from(h) * 10.0);
        t.height.push(h);
        t.apex_rt.push(1.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let s = &samples()[1..2];
    assert_eq!(view::from_spec(&t, s, br#"{"order":"evidence"}"#).unwrap().rows, vec![0, 1, 2]);
}

#[test]
fn qc_keeps_roles_and_injection_order_with_the_raw_file_counts() {
    let (mut t, mut s) = (table(), samples());
    t.state[1] = CELL_FILLED;
    let raw = t.area.clone();
    for (sample, (kind, order)) in s.iter_mut().zip([("blank", 3), ("qc", 1), ("sample", 4), ("qc", 2)]) {
        sample.kind = kind.into();
        sample.order = order;
    }
    let v = view::build(&t, &s, &Method::Sum, &[Rule::MinDetected(2)]).unwrap();
    for scope in [None, Some(&v)] {
        let doc = parse(mzlab_feat::qc::to_json(&t, &s, scope).as_bytes()).unwrap();
        let files = doc.get("file").unwrap().arr();
        assert_eq!(files.len(), s.len());
        for (file, sample) in files.iter().zip(&s) {
            assert_eq!(file.get("file").unwrap().str(), Some(sample.file.as_str()));
            assert_eq!(file.get("kind").unwrap().str(), Some(sample.kind.as_str()));
            assert_eq!(file.get("injection_order").unwrap().f64(), Some(sample.order.into()));
        }
        assert_eq!(files[1].get("filled").unwrap().f64(), Some(1.0));
        assert_eq!(files[1].get("total_area").unwrap().f64(), Some(raw[1] + raw[5] + raw[9]));
    }
    assert_eq!(t.area, raw);
}
