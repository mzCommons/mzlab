//! Tests of `gapfill`: the area on the real times and the height that a filled cell carries into the blank rule.

use super::*;

/// A cell expected at `centre` that may take an apex in the first `n` scans.
fn cell(centre: f64, n: usize) -> Todo {
    Todo {
        row: 0,
        mz: 200.0,
        centre,
        width: 0.1,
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

/// Scans every 0.02 min for 6 min: a flat signal of `level` with small ripples, from 1 to 5 min.
fn plateau(level: f64) -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.02).collect();
    let at = |(i, t): (usize, &f64)| match (1.0..=5.0).contains(t) {
        true => level * (1.0 + 0.1 * (i % 3) as f64),
        false => 0.0,
    };
    (rt.iter().enumerate().map(at).collect(), rt)
}

/// The cell of a row `width` minutes wide expected at 2 min; another row holds the highest point of the trace at 4 min.
fn beside(y: &[f64], rt: &[f64], width: f64) -> Option<(f64, f64)> {
    let t = Todo {
        width,
        i0: 75,
        i1: 126,
        ..cell(2.0, 0)
    };
    let held = [Rival {
        rt: 4.0,
        held: true,
    }];
    let p = FillParams::default();
    trace_area_in(y, (0, rt), &t, &held, 1.2, &p, &mut Vec::new())
}

/// A broad row reads the flat signal of its minutes although the top of that signal belongs to another row; a narrow one stays empty (#9380).
#[test]
fn a_broad_row_reads_a_flat_signal_held_by_another_row() {
    let (y, rt) = plateau(1e5);
    let (area, height) = beside(&y, &rt, 1.0).unwrap();
    assert!((area / (1.1e5 * 51.0 * 1.2) - 1.0).abs() < 0.02, "{area}");
    assert_eq!(height, 1.2e5);
    assert_eq!(beside(&y, &rt, 0.3), None);
    // a window in Da (unit resolution) keeps the rule of the peaks
    let p = FillParams {
        ppm: crate::axis::da(0.35),
        ..FillParams::default()
    };
    let unit = Todo {
        width: 1.0,
        i0: 75,
        i1: 126,
        ..cell(2.0, 0)
    };
    let held = [Rival {
        rt: 4.0,
        held: true,
    }];
    let got = trace_area_in(&y, (0, &rt), &unit, &held, 1.2, &p, &mut Vec::new());
    assert_eq!(got, None);
    // under the floor there is no signal to read
    let (low, _) = plateau(1e4);
    assert_eq!(beside(&low, &rt, 1.0), None);
}

/// A peak that stands out in the minutes of a broad row is the one of its own row, not a flat signal.
#[test]
fn a_broad_row_does_not_read_the_peak_of_a_neighbour() {
    let rt: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.02).collect();
    let bell = |t: &f64| 1e6 * libm::exp(-0.5 * ((t - 2.2) / 0.1).powi(2));
    let y: Vec<f64> = rt.iter().map(bell).collect();
    let t = Todo {
        width: 1.0,
        i0: 75,
        i1: 126,
        ..cell(2.0, 0)
    };
    let held = [Rival {
        rt: 2.2,
        held: true,
    }];
    let p = FillParams::default();
    let got = trace_area_in(&y, (0, &rt), &t, &held, 1.2, &p, &mut Vec::new());
    assert_eq!(got, None);
}

/// A cell of a flat signal is marked as one (a NaN apex with a payload and the height of the peak), an ordinary filled cell is not (#10146).
#[test]
fn a_flat_cell_is_told_from_an_ordinary_filled_one() {
    let (y, rt) = plateau(1e5);
    let t = Todo {
        width: 1.0,
        i0: 75,
        i1: 126,
        ..cell(2.0, 0)
    };
    let held = [Rival {
        rt: 4.0,
        held: true,
    }];
    let p = FillParams::default();
    let (_, height, flat) =
        trace_fill_in(&y, (0, &rt), &t, &held, 1.2, &p, &mut Vec::new()).unwrap();
    assert!(flat);
    // a peak of its own is not a flat signal
    let bell: Vec<f64> = rt
        .iter()
        .map(|t| 1e6 * libm::exp(-0.5 * ((t - 2.0) / 0.1).powi(2)))
        .collect();
    let (_, _, own) = trace_fill_in(&bell, (0, &rt), &t, &[], 1.2, &p, &mut Vec::new()).unwrap();
    assert!(!own);
    let mut table = Aligned::with_capacity(1, 2);
    for r in 0..2 {
        table.mz.push(200.0);
        table.rt.push(2.0);
        table.area.push(0.0);
        table.height.push(0.0);
        table.apex_rt.push(f32::NAN);
        table.width.push(f32::NAN);
        table.state.push(CELL_ABSENT);
        let _ = r;
    }
    let h = height as f32;
    assert_eq!(fill_apply(&mut table, 0, &[(0, 1e6, -h), (1, 1e6, h)]), 2);
    assert!(table.flat_cell(0, 0) && !table.flat_cell(1, 0));
    assert_eq!((table.height[0], table.height[1]), (h, h));
    assert!(table.apex_rt[0].is_nan() && table.apex_rt[1].is_nan());
}
