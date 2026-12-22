//! A tall peak or a steep background never hides, moves or invents a smaller peak: S/N on traces that are zero between their peaks, the AsLS
//! background beside a peak 10^4 to 10^7 counts high, a counted peak with many points in one piece, the apex and the figures against a sloped, a low and a zero line. Invented numbers.

use mzlab_core::manint::{edges_measure, table_text};
use mzlab_core::peak1d::find_peak;
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams};

const SIGMA: f64 = 0.05;

fn gauss(t: f64, at: f64, h: f64) -> f64 {
    h * (-0.5 * ((t - at) / SIGMA).powi(2)).exp()
}

fn times() -> Vec<f64> {
    (0..1000).map(|i| f64::from(i) * 0.01).collect()
}

/// Deterministic noise of SD 1 (twelve uniforms).
fn noise(seed: &mut u64) -> f64 {
    let mut u = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..12).map(|_| u()).sum::<f64>() - 6.0
}

/// Two peaks (3 and 6 min) of whole counts, exactly zero between them.
fn counts(tall: f64, small: f64) -> (Vec<f64>, Vec<f64>) {
    let t = times();
    let y = (t.iter())
        .map(|&x| (gauss(x, 3.0, tall) + gauss(x, 6.0, small)).round())
        .collect();
    (t, y)
}

/// The row of `table_text` for one window, by column name.
fn row(t: &[f64], y: &[f64], window: &str, columns: &str) -> impl Fn(&str) -> f64 {
    let list = |v: &[f64]| v.iter().map(f64::to_string).collect::<Vec<_>>().join(",");
    let files = format!(
        "[{{\"name\":\"a.mzML\",\"transitions\":[{{\"q1\":200.5,\"q3\":null,\"name\":\"A\",\"rt\":[{}],\"y\":[{}]}}]}}]",
        list(t),
        list(y)
    );
    let doc = format!("{{\"windows\":[{{\"file\":0,\"tr\":0,{window}}}],\"columns\":[{columns}]}}");
    let text = table_text(&files, &doc, false).unwrap();
    move |col| {
        let mut l = text.lines().map(|l| l.split(','));
        let i = l.next().unwrap().position(|h| h == col).expect(col);
        let cell = l.next().unwrap().nth(i).unwrap();
        cell.parse().unwrap_or(f64::NAN)
    }
}

#[test]
fn the_s_n_of_a_peak_does_not_depend_on_a_taller_one_in_a_trace_without_background() {
    let sn = |tall| {
        let (t, y) = counts(tall, 500.0);
        find_peak(&t, &y, Some(6.0), 0.3, 3, 3).unwrap().snr
    };
    let alone = sn(0.0);
    for tall in [1e4, 1e6, 1e8] {
        assert!(
            (sn(tall) / alone - 1.0).abs() < 0.05,
            "{tall}: {}",
            sn(tall)
        );
    }
}

#[test]
fn the_noise_of_scattered_ions_still_counts_without_a_mad() {
    // one ion of 10 counts every eighth point: the MAD is 0, the noise is not
    let (t, mut y) = counts(0.0, 100.0);
    y.iter_mut().step_by(8).for_each(|v| *v += 10.0);
    let snr = find_peak(&t, &y, Some(6.0), 0.3, 1, 3).unwrap().snr;
    // SD of 0/10 at 1 in 8 = 3.31
    assert!((snr - 100.0 / 3.31).abs() < 5.0, "{snr}");
}

#[test]
fn auto_lr_finds_a_small_peak_beside_a_tall_one_in_a_trace_without_background() {
    for small in [1e5, 3e4, 1e4, 1e3] {
        let (t, y) = counts(1e6, small);
        let r = lr_auto_integrate(&t, &y, 0.0, 10.0, LrAutoParams::default());
        let hit = (r.peaks.iter()).any(|p| t[p.lo] < 6.0 && 6.0 < t[p.hi]);
        assert!(hit, "{small}");
    }
}

#[test]
fn a_very_tall_peak_does_not_bend_the_background_into_false_peaks() {
    let t = times();
    for tall in [1e4, 1e5, 1e6, 1e7] {
        for seed in 1..=5u64 {
            let mut s = seed;
            let y: Vec<f64> = (t.iter())
                .map(|&x| {
                    100.0 + gauss(x, 3.0, tall) + gauss(x, 7.0, 1000.0) + 20.0 * noise(&mut s)
                })
                .collect();
            let lr = lr_auto_integrate(&t, &y, 0.0, 10.0, LrAutoParams::default());
            let at: Vec<f64> = lr.peaks.iter().map(|p| t[(p.lo + p.hi) / 2]).collect();
            assert_eq!(at.len(), 2, "{tall} seed {seed}: {at:?}");
        }
    }
}

#[test]
fn the_edges_apex_on_a_steep_background_is_the_peak_not_the_edge() {
    let t = times();
    for (slope, h) in [(-1800.0, 300.0), (1800.0, 300.0), (-9000.0, 1000.0)] {
        let y: Vec<f64> = (t.iter())
            .map(|&x| 100_000.0 + slope * x + gauss(x, 5.0, h))
            .collect();
        let m = edges_measure(&t, &y, 4.7, 5.3).unwrap();
        assert!((m.rt - 5.0).abs() < 0.011, "{slope}: {}", m.rt);
        assert!((m.height / h - 1.0).abs() < 0.01, "{slope}: {}", m.height);
        let cell = row(&t, &y, "\"a\":4.7,\"b\":5.3,\"baseline\":\"edges\"", "");
        assert!((cell("height") / m.height - 1.0).abs() < 1e-6);
    }
}

#[test]
fn the_figures_hold_a_line_under_zero_at_zero_as_the_area_does() {
    let t = times();
    let y: Vec<f64> = t.iter().map(|&x| gauss(x, 5.0, 1000.0)).collect();
    let low = "\"a\":4.7,\"b\":5.3,\"baseline\":\"line\",\"line\":[4.7,-500,5.3,-500]";
    let (low, zero) = (
        row(&t, &y, low, "\"fig\""),
        row(&t, &y, "\"a\":4.7,\"b\":5.3", "\"fig\""),
    );
    for col in ["area", "w_half_min", "plates", "tailing"] {
        assert_eq!(low(col), zero(col), "{col}");
    }
    // FWHM of the Gaussian: 2.3548 sigma
    assert!((low("w_half_min") - 0.1177).abs() < 0.001);
}

#[test]
fn the_background_under_a_window_measured_from_zero_is_not_signal() {
    let t = times();
    let mut s = 3;
    let y: Vec<f64> = (t.iter())
        .map(|&x| 1000.0 + 10.0 * noise(&mut s) + gauss(x, 5.0, 200.0))
        .collect();
    let sn = |base: &str| {
        let w = format!("\"a\":4.7,\"b\":5.3,\"baseline\":\"{base}\",\"noise\":[1,3]");
        row(&t, &y, &w, "\"sn\"")("sn_zone")
    };
    assert!((sn("zero") - 20.0).abs() < 3.0, "{}", sn("zero"));
    assert!((sn("edges") - 20.0).abs() < 3.0, "{}", sn("edges"));
}

/// One Poisson draw of mean `mu` (Knuth in steps of 20).
fn poisson(seed: &mut u64, mut mu: f64) -> f64 {
    let mut k = 0.0;
    while mu > 0.0 {
        let part = mu.min(20.0);
        let (stop, mut p) = ((-part).exp(), 1.0);
        loop {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            p *= (*seed >> 11) as f64 / (1u64 << 53) as f64;
            if p <= stop {
                break;
            }
            k += 1.0;
        }
        mu -= part;
    }
    k
}

#[test]
fn a_counted_peak_with_many_points_is_one_peak_with_its_whole_area() {
    // a fast cycle: 0.001 min, about 90 points across half height, 50 counts per ion, no background or a few ions
    let t: Vec<f64> = (0..10_000).map(|i| f64::from(i) * 0.001).collect();
    let sigma = 0.04;
    for (ions, tol) in [(12.0, 0.15), (20.0, 0.12), (200.0, 0.05), (5000.0, 0.01)] {
        for background in [0.0, 0.05] {
            for seed in [11u64, 12, 13] {
                let mut s = seed;
                let y: Vec<f64> = (t.iter())
                    .map(|&x| {
                        let g = ions * (-0.5 * ((x - 5.0) / sigma).powi(2)).exp();
                        50.0 * poisson(&mut s, g + background)
                    })
                    .collect();
                let r = lr_auto_integrate(&t, &y, 0.0, 10.0, LrAutoParams::default());
                let what = format!("{ions} ions, background {background}, seed {seed}");
                assert_eq!(r.peaks.len(), 1, "{what}");
                let p = r.peaks[0];
                let want = 50.0 * ions * sigma * (2.0 * std::f64::consts::PI).sqrt();
                assert!(
                    (p.area / want - 1.0).abs() < tol,
                    "{what}: {} {want}",
                    p.area
                );
                assert!(
                    p.below < 0.02 * p.area,
                    "{what}: signal under the line {}",
                    p.below
                );
            }
        }
    }
}

#[test]
fn a_background_that_moves_keeps_the_area_of_its_peaks() {
    // an analog trace: little noise, a dip under zero, a slow rise, a step down, two peaks
    let t: Vec<f64> = (0..5000).map(|i| f64::from(i) * 0.004).collect();
    let drift = |x: f64| {
        let rise = 250.0 * (x - 3.0).clamp(0.0, 15.0);
        let end = 1.0 / (1.0 + ((x - 18.7) / 0.1).exp());
        rise * end - gauss((x - 2.5) / 4.0, 0.0, 6000.0)
    };
    let sigma = 0.05;
    for (at, h) in [(10.0, 15_000.0), (14.0, 12_000.0)] {
        for seed in [5u64, 6, 7] {
            let mut s = seed;
            let y: Vec<f64> = (t.iter())
                .map(|&x| {
                    drift(x) + gauss(x, 10.0, 15_000.0) + gauss(x, 14.0, 12_000.0) + noise(&mut s)
                })
                .collect();
            let r = lr_auto_integrate(&t, &y, 0.0, 20.0, LrAutoParams::default());
            let p = (r.peaks.iter()).find(|p| (t[p.apex] - at).abs() < 0.02);
            let area = p.expect("the peak is listed").area;
            let want = h * sigma * (2.0 * std::f64::consts::PI).sqrt();
            assert!(
                (area / want - 1.0).abs() < 0.1,
                "{at} seed {seed}: {area} {want}"
            );
        }
    }
}

#[test]
fn a_peak_of_five_ions_a_point_over_an_empty_trace_is_listed_whole() {
    // 0.4 s a point, sigma 4 s: about 125 ions of 10 counts in all
    let t: Vec<f64> = (0..1500).map(|i| f64::from(i) * 0.4 / 60.0).collect();
    let sigma = 4.0 / 60.0;
    for seed in 1..=20u64 {
        let mut s = seed;
        let mut ions = 0.0;
        let y: Vec<f64> = (t.iter())
            .map(|&x| {
                let k = poisson(&mut s, 5.0 * (-0.5 * ((x - 5.0) / sigma).powi(2)).exp());
                ions += k;
                10.0 * k
            })
            .collect();
        let r = lr_auto_integrate(&t, &y, 0.0, 10.0, LrAutoParams::default());
        assert_eq!(r.peaks.len(), 1, "seed {seed}");
        let all = 10.0 * ions * 0.4 / 60.0;
        assert!(
            (r.peaks[0].area / all - 1.0).abs() < 0.12,
            "seed {seed}: {} of {all}",
            r.peaks[0].area
        );
    }
}

#[test]
fn a_burst_of_noise_is_noise_not_a_peak_left_out_of_it() {
    let t = times();
    for seed in 1..=10u64 {
        let mut s = seed;
        // zero for 7 minutes, then a noise that often comes back to zero
        let y: Vec<f64> = (t.iter())
            .map(|&x| {
                let v = 300.0 * noise(&mut s);
                if x > 7.0 {
                    v.max(0.0).round()
                } else {
                    0.0
                }
            })
            .collect();
        let r = lr_auto_integrate(&t, &y, 0.0, 10.0, LrAutoParams::default());
        let steps: f64 = y.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        let all = (steps / 2.0 / (y.len() - 1) as f64).sqrt();
        assert!(r.noise > 0.8 * all, "seed {seed}: {} of {all}", r.noise);
    }
}
