//! An absorbance drifts under its own zero with the solvent. A peak there has the area it has above zero, on every route that measures against a line:
//! the same trace moved by a constant gives the same areas. Counts never go under zero: a line on them is still held at 0.

use mzlab_core::baseline::{peak_area, Baseline};
use mzlab_core::manint::edges_measure;
use mzlab_core::peakq_auto::{auto_integrate, AutoParams};
use mzlab_core::peakq_click::{lr_click, ClickGuard};
use mzlab_core::peakq_lr::LrParams;
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams};

/// Two peaks (4 and 7 min, 80 high, sigma 4 s) on a baseline that falls by 2 a minute from `start`, with a small ripple.
fn uv(start: f64) -> (Vec<f64>, Vec<f64>) {
    let t: Vec<f64> = (0..1000).map(|i| f64::from(i) * 0.01).collect();
    let peak = |x: f64, c: f64| 80.0 * (-0.5 * ((x - c) * 15.0).powi(2)).exp();
    let y = t
        .iter()
        .enumerate()
        .map(|(i, &x)| start - 2.0 * x + peak(x, 4.0) + peak(x, 7.0) + 0.1 * (i as f64 * 2.3).sin())
        .collect();
    (t, y)
}

/// The areas (counts x s) of the first peak: line between the edges, a custom line, the click, every peak of low and of high resolution.
fn areas(start: f64) -> [f64; 5] {
    let (t, y) = uv(start);
    let e = edges_measure(&t, &y, 3.7, 4.3).unwrap();
    let [t0, y0, t1, y1] = e.line;
    let line = Baseline::Line { t0, y0, t1, y1 };
    let own = peak_area(&t, &y, 3.7, 4.3, line).unwrap()[0];
    let click = lr_click(
        &t,
        &y,
        4.0,
        false,
        &LrParams::default(),
        &ClickGuard::default(),
    );
    assert!(click.ok(), "{click:?}");
    let low = lr_auto_integrate(&t, &y, 3.0, 5.0, LrAutoParams::default());
    let high = auto_integrate(&t, &y, 3.0, 5.0, AutoParams::default());
    assert_eq!((low.peaks.len(), high.len()), (1, 1));
    [
        e.area,
        own,
        click.area,
        low.peaks[0].area * 60.0,
        high[0].area * 60.0,
    ]
}

#[test]
fn a_peak_below_zero_has_the_area_it_has_above() {
    let (up, down) = (areas(500.0), areas(-10.0));
    // the analytic area: height x sigma x sqrt(2 pi)
    let real = 80.0 * 4.0 * (2.0 * std::f64::consts::PI).sqrt();
    for (i, (u, d)) in up.iter().zip(down).enumerate() {
        assert!(
            (u - d).abs() < 0.01 * real,
            "route {i}: {u} above, {d} below"
        );
        assert!((d - real).abs() < 0.03 * real, "route {i}: {d}, not {real}");
    }
}

/// The peaks (limits and area) of high resolution on `y`.
fn high(t: &[f64], y: &[f64]) -> Vec<(usize, usize, f64)> {
    let found = auto_integrate(t, y, 0.0, 10.0, AutoParams::default());
    found.iter().map(|p| (p.lo, p.hi, p.area)).collect()
}

/// The apexes were picked on the trace cut at 0, so a trace wholly under it had no peak and one that crosses it lost some.
#[test]
fn every_peak_of_high_resolution_is_found_at_any_level() {
    let up = {
        let (t, y) = uv(40.0);
        high(&t, &y)
    };
    assert_eq!(up.len(), 2);
    for start in [10.0, -10.0, -300.0] {
        let (t, y) = uv(start);
        let down = high(&t, &y);
        assert_eq!(down.len(), 2, "from {start}: {down:?}");
        for (u, d) in up.iter().zip(&down) {
            assert_eq!((u.0, u.1), (d.0, d.1), "from {start}");
            assert!((u.2 - d.2).abs() < 1e-3 * u.2, "from {start}: {u:?} {d:?}");
        }
    }
}

/// The dip of the injection goes hundreds of units under zero: a peak of 3 beside one of 80 is still found.
#[test]
fn a_deep_dip_hides_no_small_peak() {
    let (t, mut y) = uv(-5.0);
    for (x, v) in t.iter().zip(y.iter_mut()) {
        *v -= 900.0 * (-0.5 * ((x - 1.0) * 20.0).powi(2)).exp();
        *v += 3.0 * (-0.5 * ((x - 8.5) * 15.0).powi(2)).exp();
    }
    let got = high(&t, &y);
    for c in [4.0, 7.0, 8.5] {
        assert!(
            got.iter().any(|p| t[p.0] < c && c < t[p.1]),
            "no peak at {c} min: {got:?}"
        );
    }
}

#[test]
fn a_line_on_counts_is_held_at_zero_and_on_a_trace_below_zero_at_its_lowest_point() {
    let line = Baseline::Line {
        t0: 0.0,
        y0: 1.0,
        t1: 1.0,
        y1: -3.0,
    };
    let t = [0.0, 0.5, 1.0];
    assert_eq!(peak_area(&t, &[5.0; 3], 0.0, 1.0, line).unwrap()[0], 292.5);
    let y = [5.0, 5.0, -2.0];
    assert_eq!(line.at(1.0, mzlab_core::baseline::floor(&y)), Some(-2.0));
    assert_eq!(line.at(0.5, mzlab_core::baseline::floor(&y)), Some(-1.0));
}
