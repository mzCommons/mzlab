//! Tests of `gapfill`: the area on the real times and the height that a filled cell carries into the blank rule.

use super::*;

/// A cell expected at `centre` that may take an apex in the first `n` scans.
fn cell(centre: f64, n: usize) -> Todo {
    Todo {
        row: 0,
        mz: 200.0,
        centre,
        i0: 0,
        i1: n,
    }
}

/// A filled cell with `xic` is the trapezoid on the real times: scans twice as far apart at the apex count twice, the median does not.
#[test]
fn the_xic_fill_integrates_on_the_real_times() {
    let y = [0.0, 3e4, 6e4, 1e5, 6e4, 3e4, 0.0];
    let rt = [0.0, 0.01, 0.02, 0.04, 0.06, 0.07, 0.08];
    let p = FillParams::default();
    let t = cell(0.04, 7);
    let (sum, h) = trace_area_in(&y, (0, &rt), &t, &[], 0.6, &p, &mut Vec::new()).unwrap();
    let on_times = FillParams { xic: true, ..p };
    let (xic, _) = trace_area_in(&y, (0, &rt), &t, &[], 0.6, &on_times, &mut Vec::new()).unwrap();
    assert_eq!(h, 1e5);
    assert!((sum - 2.8e5 * 0.6).abs() < 1e-6, "{sum}");
    let want = 60.0 * (0.5 * 9e4 * 0.01 + 0.5 * 1.6e5 * 0.02 * 2.0 + 0.5 * 9e4 * 0.01);
    assert!((xic - want).abs() < 1e-6, "{xic} {want}");
    assert!(format!("{p:?}").find("xic").is_none());
    assert!(format!("{:?}", FillParams { xic: true, ..p }).contains("xic: true"));
}

/// The same peak on the same background has one area, whether its row was detected or its cell is filled, and the background is not in it.
#[test]
fn a_filled_cell_and_a_detected_row_have_the_same_area_from_the_foot() {
    let n = 200;
    let rt: Vec<f64> = (0..n).map(|i| i as f64 * 0.01).collect();
    let bell = |i: usize| 1e6 * libm::exp(-((i as f64 - 100.0) / 4.0).powi(2) / 2.0);
    let on = |level: f64| -> Vec<f64> { (0..n).map(|i| level + bell(i)).collect() };
    let p = FillParams {
        foot: true,
        ..FillParams::default()
    };
    let filled = |y: &[f64]| {
        trace_area_in(y, (0, &rt), &cell(1.0, n), &[], 0.6, &p, &mut Vec::new())
            .unwrap()
            .0
    };
    let truth = 1e6 * 4.0 * (2.0 * std::f64::consts::PI).sqrt() * 0.6;
    // above the floor of 2e4 the background fills the cell to the ends of its trace
    for level in [0.0, 5e4, 3e5] {
        let y = on(level);
        let detected = crate::peak_base::area(&rt, &y, (80, 120), 0.6);
        assert!(
            (filled(&y) / truth - 1.0).abs() < 0.03,
            "{level}: {}",
            filled(&y)
        );
        assert!(
            (filled(&y) / detected - 1.0).abs() < 0.02,
            "{level}: {detected}"
        );
    }
    assert!(!format!("{:?}", FillParams::default()).contains("foot"));
    assert!(format!("{p:?}").contains("foot: true"));
}

/// A blank cell filled at a height just under the detection floor carries that height: with `quantity=height` and fold 3 a sample at twice
/// that height is dropped (with height 0 the filled blank read as clean and the row was kept).
#[test]
fn a_filled_blank_cell_carries_its_height_into_the_blank_rule() {
    use crate::filters::{self, Rule};
    use crate::filters_blank::{BlankOpts, Quantity};
    use crate::table::CELL_DETECTED;
    let h = Params::default().min_height * 0.95;
    let y = [0.0, 0.4 * h, 0.7 * h, h, 0.7 * h, 0.4 * h, 0.0];
    let p = FillParams {
        floor: 0.1 * h,
        ..FillParams::default()
    };
    let rt: Vec<f64> = (0..7).map(|i| f64::from(i) * 0.01).collect();
    let (area, height) =
        trace_area_in(&y, (0, &rt), &cell(0.03, 7), &[], 0.6, &p, &mut Vec::new()).unwrap();
    assert_eq!(height, h);
    let names: Vec<(String, String)> = (0..2)
        .map(|k| (format!("f{k}.mzML"), "00".repeat(32)))
        .collect();
    let mut s = crate::samples::propose(&names);
    s[0].kind = "blank".into();
    s[1].kind = "sample".into();
    let mut t = Aligned::with_capacity(2, 1);
    t.mz.push(200.0);
    t.rt.push(5.0);
    for (st, a, ht) in [
        (CELL_ABSENT, 0.0, 0.0),
        (CELL_DETECTED, 5.0 * area, 2.0 * h as f32),
    ] {
        t.state.push(st);
        t.area.push(a);
        t.height.push(ht);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
    }
    assert_eq!(fill_apply(&mut t, 0, &[(0, area, height as f32)]), 1);
    assert_eq!(t.state[0], CELL_FILLED);
    let o = BlankOpts {
        quantity: Quantity::Height,
        ..BlankOpts::default()
    };
    assert_eq!(
        filters::apply(&t, &s, &[Rule::BlankWith(3.0, o)]).unwrap(),
        vec![1]
    );
}
