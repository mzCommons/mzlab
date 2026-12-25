//! Normalisation by several internal standards: each row takes the factor of the standard nearest in RT, a file without a peak of a standard is
//! listed (never scaled by 1), the parameters round-trip, and the proposal ranks rows by detection rate and QC CV.

use mzlab_core::json::parse;
use mzlab_feat::filters::Rule;
use mzlab_feat::filters_blank::{BlankOpts, Quantity};
use mzlab_feat::norm::{self, Method, Reference};
use mzlab_feat::samples::propose;
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use mzlab_feat::{norm_propose, view};

const NAMES: [&str; 4] = ["a_qc1.mzML", "a_qc2.mzML", "s1.mzML", "s2.mzML"];

/// Rows (rt, areas in the four files): standard A at RT 5, a product at 6 (equidistant from both), standard B at 7, a late product at 9.
fn table(b_missing_in_s2: bool) -> Aligned {
    let b = if b_missing_in_s2 {
        [4e5, 8e5, 4e5, 0.0]
    } else {
        [4e5, 8e5, 4e5, 8e5]
    };
    let rows: [(f64, [f64; 4]); 4] = [
        (5.0, [1e6, 1e6, 2e6, 2e6]),
        (6.0, [10.0, 10.0, 20.0, 20.0]),
        (7.0, b),
        (9.0, [30.0, 30.0, 30.0, 30.0]),
    ];
    let mut t = Aligned::with_capacity(4, rows.len());
    for (i, (rt, areas)) in rows.into_iter().enumerate() {
        t.mz.push(200.0 + 50.0 * i as f64);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push(1.0);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t
}

fn samples() -> Vec<mzlab_feat::samples::Sample> {
    propose(
        &NAMES
            .iter()
            .map(|n| (n.to_string(), "00".repeat(32)))
            .collect::<Vec<_>>(),
    )
}

fn method(t: &Aligned) -> Method {
    Method::IstdNearest(vec![Reference::Id(t.id(0)), Reference::Id(t.id(2))])
}

#[test]
fn each_row_takes_the_factor_of_the_nearest_standard() {
    let (t, s) = (table(false), samples());
    let m = method(&t);
    let v = view::build(&t, &s, &m, &[]).unwrap();
    let fa = norm::factors(&t, &s, &Method::Istd(Reference::Id(t.id(0)))).unwrap();
    let fb = norm::factors(&t, &s, &Method::Istd(Reference::Id(t.id(2)))).unwrap();
    for k in 0..4 {
        // the standards themselves, the tie (first listed wins) and the row nearer to B
        assert_eq!(v.area_at(&t, 0, k), Some(t.area[k] * fa[k]));
        assert_eq!(v.area_at(&t, 1, k), Some(t.area[4 + k] * fa[k]));
        assert_eq!(v.area_at(&t, 2, k), Some(t.area[8 + k] * fb[k]));
        assert_eq!(v.area_at(&t, 3, k), Some(t.area[12 + k] * fb[k]));
    }
    let c = parse(v.counts_json().as_bytes()).unwrap();
    let st = c.get("istd").unwrap().get("standards").unwrap().arr();
    assert_eq!(st.len(), 2);
    assert_eq!(st[0].get("rows").and_then(|x| x.f64()), Some(2.0));
    assert_eq!(st[1].get("rows").and_then(|x| x.f64()), Some(2.0));
}

#[test]
fn a_file_without_a_standard_peak_is_listed_and_not_scaled_by_one() {
    let (t, s) = (table(true), samples());
    let v = view::build(&t, &s, &method(&t), &[]).unwrap();
    assert_eq!(v.unscaled, vec!["s2.mzML".to_string()]);
    assert!(v.area_at(&t, 3, 3).unwrap().is_nan());
    assert!(v.area_at(&t, 0, 3).unwrap().is_finite());
    let c = parse(v.counts_json().as_bytes()).unwrap();
    let missing = c.get("istd").unwrap().get("standards").unwrap().arr()[1]
        .get("missing")
        .unwrap()
        .arr()
        .to_vec();
    assert_eq!(missing.len(), 1);
}

#[test]
fn parameters_round_trip_and_bad_ones_are_refused() {
    let t = table(false);
    let m = method(&t);
    let back = Method::from_json(&parse(m.to_json().as_bytes()).unwrap()).unwrap();
    assert_eq!(back, m);
    let empty = parse(br#"{"method":"istd_nearest","istd":[]}"#).unwrap();
    assert!(Method::from_json(&empty).is_err());
    let twice = Method::IstdNearest(vec![Reference::Id(t.id(0)), Reference::Id(t.id(0))]);
    assert!(view::build(&t, &samples(), &twice, &[]).is_err());
    let gone = Method::IstdNearest(vec![Reference::Id(999)]);
    assert!(view::build(&t, &samples(), &gone, &[]).is_err());
}

#[test]
fn per_file_blank_comparisons_are_refused_with_per_row_factors() {
    let t = table(false);
    let o = BlankOpts {
        quantity: Quantity::NormArea,
        ..BlankOpts::default()
    };
    assert!(view::build(&t, &samples(), &method(&t), &[Rule::BlankWith(3.0, o)]).is_err());
}

#[test]
fn the_proposal_ranks_by_detection_then_qc_cv_and_scales_nothing() {
    let t = table(true);
    let c = norm_propose::propose(&t, &samples(), 0.0, 10);
    // rows 0, 1 and 3 are seen in every deciding file; B misses one. Equal rate: lower QC CV first, then the row.
    assert_eq!(
        c.iter().map(|x| x.row).collect::<Vec<_>>(),
        vec![0, 1, 3, 2]
    );
    assert!(c[3].rate < 1.0);
    assert!(norm_propose::propose(&t, &samples(), 1.0, 10)
        .iter()
        .all(|x| x.rate == 1.0));
    assert_eq!(norm_propose::propose(&t, &samples(), 0.0, 2).len(), 2);
    // as a method: the counts list the candidates with the parameters used, the areas are the measured ones
    let m = Method::IstdPropose(0.5);
    assert_eq!(
        Method::from_json(&parse(m.to_json().as_bytes()).unwrap()).unwrap(),
        m
    );
    let v = view::build(&t, &samples(), &m, &[]).unwrap();
    assert_eq!(v.area_at(&t, 0, 2), Some(t.area[2]));
    let c = parse(v.counts_json().as_bytes()).unwrap();
    let p = c.get("istd").unwrap();
    assert_eq!(p.get("min_rate").and_then(|x| x.f64()), Some(0.5));
    assert_eq!(p.get("candidates").unwrap().arr().len(), 4);
    assert!(
        Method::from_json(&parse(br#"{"method":"istd_propose","min_rate":2}"#).unwrap()).is_err()
    );
}

fn windows(t: &Aligned, a: (f64, f64), b: (f64, f64)) -> Method {
    Method::IstdWindows(vec![
        (Reference::Id(t.id(0)), a.0, a.1),
        (Reference::Id(t.id(2)), b.0, b.1),
    ])
}

#[test]
fn a_row_takes_the_standard_of_its_window_and_a_row_outside_the_nearest() {
    let (t, s) = (table(false), samples());
    // window A covers RT 5 to 7.5 (rows at 5, 6 and 7): the standard B at RT 7 is served by A, where the nearest rule gives it B
    let v = view::build(&t, &s, &windows(&t, (0.0, 7.5), (7.5, 8.5)), &[]).unwrap();
    let fa = norm::factors(&t, &s, &Method::Istd(Reference::Id(t.id(0)))).unwrap();
    let fb = norm::factors(&t, &s, &Method::Istd(Reference::Id(t.id(2)))).unwrap();
    for k in 0..4 {
        assert_eq!(v.area_at(&t, 2, k), Some(t.area[8 + k] * fa[k]));
        // RT 9 is in no window: the nearest standard (B at 7) serves it
        assert_eq!(v.area_at(&t, 3, k), Some(t.area[12 + k] * fb[k]));
    }
    let c = parse(v.counts_json().as_bytes()).unwrap();
    let i = c.get("istd").unwrap();
    assert_eq!(i.get("outside").and_then(|x| x.f64()), Some(1.0));
    let st = i.get("standards").unwrap().arr();
    assert_eq!(st[0].get("rows").and_then(|x| x.f64()), Some(3.0));
    assert_eq!(st[1].get("window").unwrap().arr().len(), 2);
    // the nearest rule keeps its bytes: no window and no outside count
    let n = view::build(&t, &s, &method(&t), &[]).unwrap().counts_json();
    assert!(!n.contains("\"window\"") && !n.contains("\"outside\""));
}

#[test]
fn window_parameters_round_trip_and_bad_ones_are_refused() {
    let t = table(false);
    let m = windows(&t, (0.0, 6.5), (6.5, 12.0));
    let back = Method::from_json(&parse(m.to_json().as_bytes()).unwrap()).unwrap();
    assert_eq!(back, m);
    for bad in [
        r#"{"method":"istd_windows","istd":[]}"#,
        r#"{"method":"istd_windows","istd":[{"id":1}]}"#,
    ] {
        assert!(
            Method::from_json(&parse(bad.as_bytes()).unwrap()).is_err(),
            "{bad}"
        );
    }
    // an empty or reversed window is an error, never skipped
    assert!(view::build(&t, &samples(), &windows(&t, (6.0, 6.0), (6.5, 12.0)), &[]).is_err());
    assert!(view::build(&t, &samples(), &windows(&t, (9.0, 6.0), (6.5, 12.0)), &[]).is_err());
}

/// Standard B of `table(false)` was not found in s2: the gap filling gave its cell a trace of noise.
fn table_with_a_filled_standard() -> Aligned {
    let mut t = table(false);
    let c = t.cell(2, 3);
    (t.area[c], t.state[c]) = (500.0, CELL_FILLED);
    t
}

#[test]
fn a_file_scaled_by_a_gap_filled_standard_is_listed_with_its_ratio() {
    let (t, s) = (table_with_a_filled_standard(), samples());
    let (a, b) = (Reference::Id(t.id(0)), Reference::Id(t.id(2)));
    let window = |r: &Reference, from: f64, to: f64| (r.clone(), from, to);
    for m in [
        Method::Istd(b.clone()),
        method(&t),
        Method::IstdWindows(vec![window(&a, 0.0, 6.5), window(&b, 6.5, 20.0)]),
    ] {
        let v = view::build(&t, &s, &m, &[]).unwrap();
        // the values stay: the area can be a weak or late peak, and only the user can tell
        assert_eq!(v.area_at(&t, 3, 3), Some(30.0 * 4e5 / 500.0));
        let text = format!("{{\"counts\":{}}}", v.counts_json());
        let d = parse(text.as_bytes()).unwrap();
        let f = d.get("counts").unwrap().get("istd_filled").unwrap();
        assert_eq!(f.get("total").and_then(|x| x.f64()), Some(1.0));
        let one = &f.get("files").unwrap().arr()[0];
        assert_eq!(
            one.get("id").and_then(|x| x.f64()),
            Some(f64::from(t.id(2)))
        );
        assert_eq!(one.get("file").and_then(|x| x.str()), Some("s2.mzML"));
        assert_eq!(one.get("ratio").and_then(|x| x.f64()), Some(500.0 / 4e5));
        assert_eq!(
            norm::filled::warnings(&text),
            ["warn.flow.filter.istdFilled"]
        );
    }
}

#[test]
fn a_filled_cell_that_is_not_a_standard_says_nothing() {
    let (t, s) = (table_with_a_filled_standard(), samples());
    for m in [Method::Istd(Reference::Id(t.id(0))), Method::Median] {
        let counts = view::build(&t, &s, &m, &[]).unwrap().counts_json();
        assert!(!counts.contains("istd_filled"), "{counts}");
        assert!(norm::filled::warnings(&format!("{{\"counts\":{counts}}}")).is_empty());
    }
}

#[test]
fn a_gap_filled_cell_is_not_a_detection_of_the_proposal() {
    let t = table_with_a_filled_standard();
    let c = norm_propose::propose(&t, &samples(), 0.0, 10);
    assert_eq!(c.iter().find(|x| x.row == 2).unwrap().rate, 0.75);
    assert!(norm_propose::propose(&t, &samples(), 0.9, 10)
        .iter()
        .all(|x| x.row != 2));
}
