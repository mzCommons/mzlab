//! A trace read fast has hundreds of points per peak: neighbours are averaged before the search of `peaks.rs`, and the peaks found go back to the
//! points of the trace. `group_of` chooses how many.

use super::*;

/// Points a trace keeps at least when neighbours are averaged before the search.
const DENSE: usize = 500;
/// Under this many points the narrowest peak decides alone: the search at full density still finds the peaks, it only loses a part of the wide ones.
const SHORT: usize = 7_500;
/// The fewest points worth averaging: under 3 the search at full density still follows the peaks.
const PAYS: usize = 3;

/// How many neighbouring points `detect_full` averages into one: a run read fast has hundreds of points per peak, and then the borders stop at the
/// ripple of the noise, the baseline of a long trace climbs the peaks and the wavelets take a time that grows with the square of the points.
/// The narrow peaks keep 3 points of sigma, so a long run of peaks of a few points is searched as it is (1). Two peaks narrower than all the others
/// (a valve that turns, the injection) do not decide for a long run: they keep at least one point across their half height.
pub(super) fn group_of(y: &[f64]) -> usize {
    let most = y.len() / DENSE;
    if most < PAYS {
        return 1;
    }
    let sure = 20.0 * noise_level(y);
    let mut widths: Vec<usize> = Vec::new();
    // where peaks fill the run, or are all weak, none stands clear of the noise: the tallest speaks for them
    let mut tallest = (0.0, 0);
    for (k, part) in y.chunks(y.len().div_ceil(64)).enumerate() {
        let low = part.iter().copied().fold(f64::INFINITY, f64::min);
        let top = (0..part.len()).fold(0, |a, i| if part[i] > part[a] { i } else { a });
        let height = part[top] - low;
        if height <= sure && height <= tallest.0 {
            continue;
        }
        let (half, at) = ((part[top] + low) / 2.0, k * y.len().div_ceil(64) + top);
        let after = y[at..].iter().take_while(|&&v| v > half).count();
        let before = y[..at].iter().rev().take_while(|&&v| v > half).count();
        if height > tallest.0 {
            tallest = (height, before + after);
        }
        // a spike of one or two points is not a peak
        if height > sure && before + after >= 3 {
            widths.push(before + after);
        }
    }
    if widths.is_empty() {
        widths.push(tallest.1);
    }
    crate::sortc::ord(&mut widths);
    let usual = widths[if widths.len() < 8 || y.len() < SHORT {
        0
    } else {
        2
    }];
    let g = ((usual as f64 / 2.355 / 3.0) as usize)
        .min(widths[0])
        .min(most);
    if g < PAYS {
        1
    } else {
        g
    }
}

/// `detect_full` on the means of `g` neighbouring points, brought back to the points of the trace: areas are those of the means.
pub(super) fn detect_grouped(rt: &[f64], y: &[f64], params: Params, g: usize) -> Detection {
    let n = y.len();
    let mean = |v: &[f64]| -> Vec<f64> {
        v.chunks(g)
            .map(|c| c.iter().sum::<f64>() / c.len() as f64)
            .collect()
    };
    let (rg, yg) = (mean(rt), mean(y));
    let mut d = search(&rg, &yg, params);
    if d.yc.is_empty() {
        return d;
    }
    let base: Vec<f64> = yg.iter().zip(&d.yc).map(|(a, b)| a - b).collect();
    d.yc = (0..n).map(|i| y[i] - interp(rt[i], &rg, &base)).collect();
    d.ys = savgol(&d.yc, params.smooth, 2)
        .into_iter()
        .map(|v| v.max(0.0))
        .collect();
    d.noise = noise_level(&d.yc).max(1e-9);
    // the 5 means of the search flatten a peak of 2 points of sigma: its height is read on a window of the width of 2
    let top = savgol(&d.yc, 2 * g + 1, 2);
    for p in &mut d.peaks {
        let first = p.apex_i * g;
        p.apex_i =
            (first..(first + g).min(n)).fold(first, |a, i| if d.ys[i] > d.ys[a] { i } else { a });
        p.height = (first..(first + g).min(n)).fold(0.0, |a: f64, i| a.max(top[i]));
        (p.lo, p.hi) = (p.lo * g, (p.hi * g + g - 1).min(n - 1));
        p.n_scans = p.hi - p.lo + 1;
    }
    d
}
