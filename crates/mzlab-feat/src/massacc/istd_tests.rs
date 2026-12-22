//! The numbers of a standard against a peak of known area and width, on the traces `measure` makes: only the scans over the intensity floor are in them.
use super::*;

const FLOOR: f64 = 1e3;
/// Minutes between two scans.
const DT: f64 = 0.01;

/// The trace of a run of 20 minutes whose scan at `rt` holds `y(rt)` counts, without the scans under the floor.
fn trace(y: impl Fn(f64) -> f64) -> Trace {
    let mut t = Trace::default();
    let rt = |i: usize| i as f64 * DT;
    for i in 0..=2000 {
        let v = y(rt(i));
        if v >= FLOOR {
            t.rt.push(rt(i));
            t.sum.push(v);
            t.beside
                .push((rt(i.saturating_sub(1)), rt((i + 1).min(2000))));
        }
    }
    t
}

fn gauss(rt: f64, centre: f64, sd: f64, h: f64) -> f64 {
    h * libm::exp(-0.5 * ((rt - centre) / sd).powi(2))
}

/// Counts x seconds of a Gaussian with `sd` in minutes.
fn whole(sd: f64, h: f64) -> f64 {
    h * sd * 60.0 * (2.0 * std::f64::consts::PI).sqrt()
}

#[test]
fn a_gaussian_keeps_its_area_and_its_width() {
    let s = of_trace(&trace(|x| gauss(x, 10.0, 0.05, 1e6)), FLOOR).unwrap();
    assert!((s.area / whole(0.05, 1e6) - 1.0).abs() < 0.002, "{s:?}");
    assert!((s.fwhm.unwrap() / (2.354_82 * 0.05) - 1.0).abs() < 0.01);
    assert!((s.rt - 10.0).abs() < 1e-9);
}

#[test]
fn the_time_between_two_signals_is_not_area() {
    // one scan of noise, eight minutes before the peak
    let stray = |x: f64| if (x - 2.0).abs() < DT / 2.0 { 2e3 } else { 0.0 };
    let s = of_trace(&trace(|x| stray(x) + gauss(x, 10.0, 0.05, 1e6)), FLOOR).unwrap();
    assert!((s.area / whole(0.05, 1e6) - 1.0).abs() < 0.002, "{s:?}");
}

#[test]
fn the_width_does_not_reach_for_a_far_scan() {
    // the peak falls from over half to nothing in one scan; the next signal is minutes away
    let y = |x: f64| match (x / DT).round() as i64 {
        999 | 1001 => 8e3,
        1000 => 1e4,
        200 | 1800 => 2e3,
        _ => 0.0,
    };
    let s = of_trace(&trace(y), FLOOR).unwrap();
    // 5e3 is reached at 5/8 of the step from zero to 8e3, on both sides
    let want = 2.0 * DT + 2.0 * DT * 3.0 / 8.0;
    assert!((s.fwhm.unwrap() - want).abs() < 1e-9, "{s:?}");
    // a floor over half the top: the scan next to it may still be over half
    assert_eq!(of_trace(&trace(y), 6e3).unwrap().fwhm, None);
}

#[test]
fn a_peak_cut_by_the_end_of_the_run_has_no_width() {
    let s = of_trace(&trace(|x| gauss(x, 0.0, 0.05, 1e6)), FLOOR).unwrap();
    assert_eq!(s.fwhm, None);
    assert!((s.area / (whole(0.05, 1e6) / 2.0) - 1.0).abs() < 0.002);
}

#[test]
fn the_spread_of_the_areas_is_the_sample_one_and_needs_three_files() {
    // 90, 100, 110: mean 100, sample standard deviation 10
    assert!((area_rsd(&[90.0, 100.0, 110.0]).unwrap() - 0.1).abs() < 1e-12);
    assert_eq!(area_rsd(&[90.0, 110.0]), None);
    assert_eq!(area_rsd(&[0.0; 4]), None);
}
