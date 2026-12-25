//! The same run read more often has the same peaks and the same areas. A UV detector at 20 Hz gives more than 20,000 points in 20 minutes, with
//! hundreds of them in one peak: the background of the one-click integration must stay under the peak, not climb it.

use mzlab_core::peakq_auto::{auto_integrate, AutoParams};
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams};

/// Retention time (min), sigma (s) and height of the peaks of `run`.
const PEAKS: [(f64, f64, f64); 5] = [
    (4.0, 3.0, 100.0),
    (8.0, 5.0, 300.0),
    (12.0, 2.0, 50.0),
    (16.0, 8.0, 200.0),
    (20.0, 4.0, 80.0),
];

/// 25 minutes in `n` points: `PEAKS` on a level that starts at `start` and drifts by `drift` a minute, with a little noise.
fn run(n: usize, start: f64, drift: f64) -> (Vec<f64>, Vec<f64>) {
    let t: Vec<f64> = (0..n).map(|i| 25.0 * i as f64 / n as f64).collect();
    let mut seed = 5u64;
    let mut noise = || {
        seed = (seed.wrapping_mul(6364136223846793005)).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0
    };
    let peak = |x: f64| -> f64 {
        (PEAKS.iter())
            .map(|(c, s, h)| h * (-0.5 * ((x - c) * 60.0 / s).powi(2)).exp())
            .sum()
    };
    let y = (t.iter())
        .map(|&x| start + drift * x + peak(x) + 0.15 * noise())
        .collect();
    (t, y)
}

/// The windows (indices) and areas (x s) of every peak found, with low and with high resolution.
fn found(t: &[f64], y: &[f64]) -> [Vec<(usize, usize, f64)>; 2] {
    let end = t[t.len() - 1];
    let low = lr_auto_integrate(t, y, 0.0, end, LrAutoParams::default());
    let high = auto_integrate(t, y, 0.0, end, AutoParams::default());
    [
        (low.peaks.iter())
            .map(|p| (p.lo, p.hi, p.area * 60.0))
            .collect(),
        (high.iter()).map(|p| (p.lo, p.hi, p.area * 60.0)).collect(),
    ]
}

#[test]
fn many_points_in_a_peak_do_not_take_its_area() {
    // level, a baseline that falls under zero, one that rises
    for (start, drift) in [(20.0, 0.0), (20.0, -1.5), (5.0, 1.5)] {
        for n in [3_000, 12_000, 19_990, 20_010, 30_000, 60_000] {
            let (t, y) = run(n, start, drift);
            for (route, got) in ["low", "high"].iter().zip(found(&t, &y)) {
                let at = format!("{route}, {n} points, {start} {drift:+}/min");
                assert_eq!(got.len(), PEAKS.len(), "{at}: {got:?}");
                for ((c, s, h), (lo, hi, area)) in PEAKS.iter().zip(got) {
                    let real = h * s * (2.0 * std::f64::consts::PI).sqrt();
                    assert!(t[lo] < *c && *c < t[hi], "{at}: the peak at {c} min");
                    assert!(
                        (area / real - 1.0).abs() < 0.05,
                        "{at}: {area:.0} at {c} min, not {real:.0}"
                    );
                }
            }
        }
    }
}
