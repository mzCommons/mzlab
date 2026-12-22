//! What `lr_auto_integrate` reads off a trace before it looks for peaks: its noise, the counts of one ion and the automatic smoothing.

use crate::ionstat::quantum;
use crate::peak1d::{outside_runs, PEAK_RUN};
use crate::peaks::{noise_level, savgol};

/// The MAD noise of the first differences; when more than half the steps are equal (a flat or regular trace) their RMS instead, so the noise is never
/// zero. Where most steps are 0 (a trace that is zero between its peaks) only the steps outside the peaks count (`PEAK_RUN` points moving in a row),
/// and at least the smallest step (one ion of a counting trace): a tall peak is not the noise of a small one.
pub(super) fn robust_noise(y: &[f64]) -> f64 {
    let mad = noise_level(y);
    if mad > 0.0 {
        return mad;
    }
    let d: Vec<f64> = y.windows(2).map(|w| w[1] - w[0]).collect();
    let rms =
        |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64 / 2.0).sqrt();
    let moves: Vec<bool> = d.iter().map(|v| *v != 0.0).collect();
    let least = (d.iter().map(|v| v.abs()).filter(|v| *v > 0.0)).fold(f64::INFINITY, f64::min);
    if 2 * moves.iter().filter(|m| **m).count() >= d.len() || least.is_infinite() {
        return rms(&d).max(1e-9);
    }
    let quiet: Vec<f64> = (d.iter().zip(outside_runs(&moves, PEAK_RUN + 1)))
        .filter_map(|(v, keep)| keep.then_some(*v))
        .collect();
    rms(&quiet).max(least)
}

/// The counts of one ion on a counting trace (`ionstat::quantum`, accepted); `None` for any other trace.
pub(super) fn one_ion(y: &[f64]) -> Option<f64> {
    quantum(y).filter(|q| q.accepted).map(|q| q.q)
}

/// The share of the FWHM (points) of the tallest peak taken as the automatic half window (tools/synthetic_data_jagged.py, PR body).
pub const AUTO_FRAC: f64 = 0.4;

/// The central weight of the quadratic Savitzky-Golay filter of half window `m`: the variance it leaves of a white noise.
pub(super) fn sg_variance(m: usize) -> f64 {
    let mf = m as f64;
    3.0 * (3.0 * mf * mf + 3.0 * mf - 1.0)
        / ((2.0 * mf - 1.0) * (2.0 * mf + 1.0) * (2.0 * mf + 3.0))
}

/// The automatic half window: `AUTO_FRAC` of the FWHM of the tallest maximum of a coarse smoothing (window 5), between 2 and 30 points. On a
/// counting trace (`ion`: the counts of one) with many points per peak, chance dips under half height cut that FWHM short. There the coarse window
/// first widens until half the height is 4 times the Poisson noise of the maximum, then the FWHM is read again with the window it gave until it
/// stops growing.
pub(super) fn auto_half(d: &[f64], ion: Option<f64>) -> usize {
    let smooth = |m: usize| savgol(d, 2 * m + 1, 2);
    let mut c = smooth(2);
    let Some(q) = ion else {
        return share_of_fwhm(&c);
    };
    for m in 3..=30.min((d.len() - 1) / 2) {
        let top = c.iter().copied().fold(0.0, f64::max);
        if 4.0 * (q * top * sg_variance(m - 1)).sqrt() <= top / 2.0 {
            break;
        }
        c = smooth(m);
    }
    let mut m = share_of_fwhm(&c);
    loop {
        let next = share_of_fwhm(&smooth(m));
        if next <= m {
            return m;
        }
        m = next;
    }
}

fn share_of_fwhm(c: &[f64]) -> usize {
    let top = (0..c.len()).fold(0, |m, i| if c[i] > c[m] { i } else { m });
    let h = c[top] / 2.0;
    let (mut l, mut r) = (top, top);
    while l > 0 && c[l] > h {
        l -= 1;
    }
    while r + 1 < c.len() && c[r] > h {
        r += 1;
    }
    (((r - l) as f64 * AUTO_FRAC).round() as usize).clamp(2, 30)
}
