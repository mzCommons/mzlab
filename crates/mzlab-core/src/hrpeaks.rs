//! Peaks and line of a high-resolution PROFILE spectrum (TOF, Orbitrap, FT-ICR). The spacing of its points grows with m/z, so a gap is judged against the
//! points around it, never against one step for the whole spectrum. Reference: `hr_peaks` and `hr_zeros` of `mzlab/peaks.py` (`tests/specpeaks_parity.rs`).

use crate::specpeaks::order_by_f64;

/// The spacing of the points is at most this share of m/z: points further apart are single ones, not a peak.
const WIDEST: f64 = 1e-4;

/// One peak: m/z, height, first and last point.
pub(crate) struct Top {
    pub mz: f64,
    pub y: f64,
    pub span: (usize, usize),
}

/// The spacings read around a gap are those of points no further than this share of m/z: beyond it the spacing is another one.
const NEAR: f64 = 0.02;

/// The step around the points `i - 1` and `i`: the shortest of the three spacings before and after, never below `step`.
fn local(mz: &[f64], i: usize, step: f64) -> f64 {
    let around = i.saturating_sub(3).max(1)..=(i + 3).min(mz.len() - 1);
    let near = |j: &usize| {
        *j != i && mz[*j] - mz[i] <= NEAR * mz[i] && mz[i - 1] - mz[*j - 1] <= NEAR * mz[i]
    };
    let shortest = around
        .filter(near)
        .map(|j| mz[j] - mz[j - 1])
        .fold(f64::INFINITY, f64::min);
    shortest.min(WIDEST * mz[i]).max(step)
}

/// Do the points `i - 1` and `i` follow each other, with no point left out between them? `ppm`: how far the points of one ion may lie from one another in
/// a sum of scans (0 for one scan).
pub(crate) fn next_to(mz: &[f64], i: usize, step: f64, ppm: f64) -> bool {
    mz[i] - mz[i - 1] <= (1.5 * local(mz, i, step)).max(1e-6 * ppm * mz[i])
}

/// The highest intensity within half of `ppm` on each side: points of scans that moved a little from one another alternate in their mean, and those
/// teeth are no valleys.
fn envelope(mz: &[f64], y: &[f64], ppm: f64) -> Vec<f64> {
    let mut a = 0;
    (0..mz.len())
        .map(|i| {
            let half = 0.5e-6 * ppm * mz[i];
            while mz[i] - mz[a] > half {
                a += 1;
            }
            let near = (a..mz.len()).take_while(|&j| mz[j] - mz[i] <= half);
            near.map(|j| y[j]).fold(0.0, f64::max)
        })
        .collect()
}

/// What the spectrum is made of: the values of `scans` scans over `scans` (1 for a sum too), whose points lie up to `ppm` from one another (0 for one scan).
#[derive(Clone, Copy)]
pub struct Made {
    pub scans: usize,
    pub ppm: f64,
}

impl Made {
    /// `scans` scans, their mean or their `sum`.
    pub fn of(hr: &crate::iteminfo::HrProfile, scans: usize, sum: bool) -> Made {
        Made {
            scans: if sum { 1 } else { scans.max(1) },
            ppm: if scans > 1 { hr.ppm } else { 0.0 },
        }
    }
}

/// The tops: a peak ends where `joined(i)` is false for its next point, or at a valley under half of the lower of the two tops beside it (valleys
/// narrower than `made.ppm` do not count, nor, in detector counts, those no deeper than three sigma of their noise). m/z = the mean of the points above half height, weighted by them; height = the highest point.
pub(crate) fn tops(mz: &[f64], y: &[f64], made: Made, joined: impl Fn(usize) -> bool) -> Vec<Top> {
    let mut out = Vec::new();
    let e = envelope(mz, y, made.ppm);
    let n = made.scans as f64;
    // the sum of the scans is made of whole numbers: counts, whose noise is known
    let counts = y
        .iter()
        .all(|v| (v * n - (v * n).round()).abs() <= 1e-6 * (v * n).max(1.0));
    let deep = |low: f64, top: f64| {
        low < 0.5 * top && !(counts && (top - low) * n <= 3.0 * ((top + low) * n).sqrt())
    };
    // the running peak: its first point and its top; the lowest point after the top
    let (mut a, mut top, mut low) = (0usize, 0usize, 0usize);
    let mut close = |a: usize, b: usize, top: usize| {
        if y[top] <= 0.0 {
            return;
        }
        let (mut s, mut m) = (0.0, 0.0);
        for i in (a..b).filter(|i| y[*i] >= y[top] / 2.0) {
            s += y[i];
            m += y[i] * mz[i];
        }
        out.push(Top {
            mz: m / s,
            y: y[top],
            span: (a, b - 1),
        });
    };
    for i in 1..mz.len() {
        if !joined(i) {
            close(a, i, top);
            (a, top, low) = (i, i, i);
        } else if deep(e[low], y[top].min(y[i])) {
            close(a, low + 1, top);
            (a, top, low) = (low + 1, i, i);
        } else if y[i] > y[top] {
            (top, low) = (i, i);
        } else if e[i] < e[low] {
            low = i;
        }
    }
    if !mz.is_empty() {
        close(a, mz.len(), top);
    }
    out
}

/// The peaks (m/z, height) of a spectrum, those lower than `min_rel` x the highest left out.
pub fn hr_peaks(
    mz: &[f64],
    y: &[f64],
    step: f64,
    made: Made,
    min_rel: f64,
) -> (Vec<f64>, Vec<f64>) {
    let least = min_rel * y.iter().copied().fold(0.0, f64::max);
    let all = tops(mz, y, made, |i| next_to(mz, i, step, made.ppm));
    all.iter()
        .filter(|t| t.y >= least)
        .map(|t| (t.mz, t.y))
        .unzip()
}

/// The points with the zeros that the converter left out put back next to each gap (`specpeaks::pad_zeros` with the local step).
pub fn hr_zeros(mz: &[f64], y: &[f64], step: f64, made: Made) -> (Vec<f64>, Vec<f64>) {
    if mz.len() < 2 {
        return crate::specpeaks::pad_zeros(mz, y, step);
    }
    let (mut om, mut oy) = (mz.to_vec(), y.to_vec());
    for i in (1..mz.len()).filter(|&i| !next_to(mz, i, step, made.ppm)) {
        let s = local(mz, i, step);
        om.extend([mz[i - 1] + s, mz[i] - s]);
    }
    oy.resize(om.len(), 0.0);
    let o = order_by_f64(&om, false);
    (
        o.iter().map(|&i| om[i]).collect(),
        o.iter().map(|&i| oy[i]).collect(),
    )
}

#[cfg(test)]
#[path = "hrpeaks_tests.rs"]
mod tests;
