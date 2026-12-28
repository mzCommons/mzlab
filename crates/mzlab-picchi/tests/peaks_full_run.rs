//! `detect_full` on invented runs that peaks fill from start to end (DETECT-FULL-RUN): nothing is left flat to read the noise on, and the peaks are
//! still found with their areas. Smooth noise alone, and a run with a flat part, give no more peaks than there are.

use mzlab_picchi::peaks::{detect_full, Params};

struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 = (self.0)
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.unit()).sum::<f64>() - 6.0
    }
}

/// Peaks of height 1,000 (+-`spread`) every `every` sigma up to `end` of the run, on a base of 100: the trace and `(centre, height)`.
fn run(
    n: usize,
    sigma: f64,
    every: f64,
    end: f64,
    noise: f64,
    spread: f64,
) -> (Vec<f64>, Vec<(f64, f64)>) {
    let mut rng = Rng(9);
    let mut y: Vec<f64> = (0..n).map(|_| 100.0 + noise * rng.normal()).collect();
    let mut peaks = Vec::new();
    let mut c = every * sigma * 0.6;
    while c < end * n as f64 - every * sigma * 0.3 {
        let h = 1_000.0 * (1.0 + spread * (2.0 * rng.unit() - 1.0));
        let near = (c - 7.0 * sigma).max(0.0) as usize..((c + 7.0 * sigma) as usize).min(n);
        for i in near {
            y[i] += h * (-0.5 * ((i as f64 - c) / sigma).powi(2)).exp();
        }
        peaks.push((c, h));
        c += every * sigma;
    }
    (y, peaks)
}

fn minutes(n: usize) -> Vec<f64> {
    (0..n).map(|i| i as f64 / 60.0).collect()
}

#[test]
fn a_run_full_of_peaks_gives_them_with_their_areas() {
    for (every, sigma) in [8.0, 10.0]
        .into_iter()
        .flat_map(|e| [9.0, 20.0, 40.0].map(|s| (e, s)))
    {
        for n in [5_000, 12_000, 30_000] {
            for (noise, spread) in [(0.0, 0.0), (10.0, 0.5), (50.0, 0.0)] {
                let case = format!("every {every}, sigma {sigma}, {n} points, noise {noise}");
                let (y, peaks) = run(n, sigma, every, 1.0, noise, spread);
                let d = detect_full(&minutes(n), &y, Params::default());
                let mut ratios: Vec<f64> = (peaks.iter())
                    .filter_map(|&(c, h)| {
                        let near = |p: &&_| (at(p) - c).abs() < sigma;
                        let p = d.peaks.iter().find(near)?;
                        Some(p.area * 60.0 / (h * sigma * std::f64::consts::TAU.sqrt()))
                    })
                    .collect();
                let (found, all) = (ratios.len(), peaks.len());
                assert!(found * 10 >= all * 9, "{case}: {found} of {all}");
                // where noise already gives the ordinary search more peaks than there are, that search stands
                if noise < 50.0 {
                    assert!(d.peaks.len() <= all + all / 10, "{case}: {}", d.peaks.len());
                    ratios.sort_by(f64::total_cmp);
                    let middle = ratios[found / 2];
                    assert!((0.9..1.1).contains(&middle), "{case}: area {middle}");
                }
            }
        }
    }
}

fn at(p: &mzlab_picchi::peaks::Peak) -> f64 {
    p.apex_i as f64
}

#[test]
fn smooth_noise_is_not_a_run_full_of_peaks() {
    // the noise of a detector that averages: as smooth as peaks, but its valleys stay at any height
    let mut found = 0;
    for (seed, width) in (1..9).flat_map(|s| [(s, 3usize), (s, 8)]) {
        let mut rng = Rng(seed);
        let n = 6_000;
        let raw: Vec<f64> = (0..n + 6 * width).map(|_| rng.normal()).collect();
        let mean =
            |v: &[f64]| -> Vec<f64> { v.windows(width).map(|w| w.iter().sum::<f64>()).collect() };
        let y: Vec<f64> = mean(&mean(&mean(&raw)))[..n]
            .iter()
            .map(|v| 1_000.0 + 10.0 * v)
            .collect();
        found += detect_full(&minutes(n), &y, Params::default()).peaks.len();
    }
    assert!(found < 160, "{found} peaks in 16 runs of noise");
}

#[test]
fn half_a_run_of_peaks_keeps_its_flat_half_empty() {
    let (y, peaks) = run(12_000, 20.0, 10.0, 0.4, 5.0, 0.3);
    let d = detect_full(&minutes(12_000), &y, Params::default());
    assert_eq!(d.peaks.len(), peaks.len());
    assert!(d.peaks.iter().all(|p| p.apex_i < 4_900));
}
