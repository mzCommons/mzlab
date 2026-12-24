//! The area of a peak above its own base (`area_base` = `foot` of `features.detect`), the same for a detected row, a piece of a cut row and a filled cell.
//! The edges of a row run along the background, so an area down to zero is mostly background when the peak is weak, and a line between the edges alone
//! still sums the noise between them. Here the limits are drawn in to the feet of the peak and the line joins the background beside them.

use crate::quality::{median, trapezoid};

/// Scans beyond a limit whose median is the background on that side.
const BESIDE: usize = 10;
/// Fewer scans than this beside a limit (start or end of the file) say nothing of the background.
const FEWEST: usize = 3;
/// Scans on each side of a point in its running mean.
const HALF: usize = 2;
/// Scans beyond the edges that give the noise: the flank of a detected row (`QParams::pad`), so that a filled cell with a longer trace is measured alike.
const FLANK: usize = 15;
/// The foot is where the running mean comes within this many times the noise of the base.
const REACH: f64 = 0.5;
/// The limits and the base depend on each other; they settle in two or three rounds.
const ROUNDS: usize = 4;

/// The limits of a peak at its feet and the background at each of them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Base {
    from: usize,
    to: usize,
    left: f64,
    right: f64,
}

fn mean_around(y: &[f64], i: usize) -> f64 {
    let s = &y[i.saturating_sub(HALF)..(i + HALF + 1).min(y.len())];
    s.iter().sum::<f64>() / s.len() as f64
}

/// The noise from scan to scan: a slow background and the peak itself hardly move the median of the differences.
fn noise(y: &[f64]) -> f64 {
    let mut d: Vec<f64> = y.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    1.4826 * median(&mut d) / core::f64::consts::SQRT_2
}

/// The noise with the slope of the signal taken out (second differences): on the flanks of a peak `noise` is mostly their slope.
fn noise_off_slope(y: &[f64]) -> f64 {
    let mut d: Vec<f64> = y
        .windows(3)
        .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
        .collect();
    1.4826 * median(&mut d) / libm::sqrt(6.0)
}

/// A side where the signal rises again by more than this share of the height of the peak (and `RISE_NOISE` times the noise) is a valley before a neighbour.
const RISE: f64 = 0.05;
const RISE_NOISE: f64 = 3.0;
/// A side still above this share of the height of the peak over the lowest signal around it is a cut between two peaks, not a foot, even when the noise hides
/// the rise: with the test of the rise alone the noise decided whether two fused peaks kept their area or lost half of it. Both the level over the lowest
/// signal and the peak over the level must stand out of the noise (`CUT_NOISE`, `STANDS` times), or a background that drifts under noise would be a cut.
const CUT: f64 = 0.4;
const CUT_NOISE: f64 = 3.0;
const STANDS: f64 = 2.0;

/// What of a trace does not change while the limits settle, taken once: every round looks at the same signal around the peak.
struct Around<'a> {
    y: &'a [f64],
    /// First scan of `means`.
    start: usize,
    /// The running mean of every scan around the peak. They reach `FLANK` scans beyond the edges, more than `BESIDE + HALF`, so the ones `beside` reads are
    /// those of the whole trace.
    means: Vec<f64>,
    /// Height of the peak.
    apex: f64,
    noise: f64,
    noise_off_slope: f64,
    /// Lowest running mean: the background of a peak with a neighbour on both sides, where few scans are free.
    lowest: f64,
}

impl<'a> Around<'a> {
    fn new(y: &'a [f64], lo: usize, hi: usize, apex: f64) -> Self {
        let start = lo.saturating_sub(FLANK);
        let near = &y[start..(hi + 1 + FLANK).min(y.len())];
        let means: Vec<f64> = (0..near.len()).map(|i| mean_around(near, i)).collect();
        Around {
            y,
            start,
            apex,
            noise: noise(near),
            noise_off_slope: noise_off_slope(near),
            lowest: means.iter().copied().fold(f64::INFINITY, f64::min),
            means,
        }
    }

    fn mean(&self, i: usize) -> f64 {
        self.means[i - self.start]
    }

    /// The highest running mean of the scans `r`, or `level` when none is higher.
    fn top(&self, r: core::ops::Range<usize>, level: f64) -> f64 {
        self.means[r.start - self.start..r.end - self.start]
            .iter()
            .copied()
            .fold(level, f64::max)
    }

    /// The background at the limits `a` and `z`: the median beside each one, never above the signal at the limit. A side where the file ends, or where a
    /// neighbour begins, takes the background of the other: two fused peaks are cut at the valley, down to the background of both, for a line from the valley
    /// would take half of their area away.
    fn beside(&self, a: usize, z: usize) -> (f64, f64) {
        let (la, rz) = (self.mean(a), self.mean(z));
        let (floor, sd) = (self.lowest, self.noise_off_slope);
        let top = self.top(a..z + 1, la);
        let cut = |v: f64| {
            v - floor > (CUT * (self.apex - floor)).max(CUT_NOISE * sd) && top - v > STANDS * sd
        };
        let of = |r: core::ops::Range<usize>, level: f64| {
            let top = self.top(r.clone(), level);
            let valley = top - level > (RISE * (self.apex - level)).max(RISE_NOISE * self.noise);
            if r.len() < FEWEST || valley {
                return None;
            }
            let mut v = [0.0; BESIDE];
            let v = &mut v[..r.len()];
            v.copy_from_slice(&self.y[r]);
            let m = median(v);
            (!cut(m.min(level))).then_some(m)
        };
        let l = of(a.saturating_sub(BESIDE)..a, la);
        let r = of(z + 1..(z + 1 + BESIDE).min(self.y.len()), rz);
        let (l, r) = match (l, r) {
            (None, None) => (floor, floor),
            _ => (l.or(r).unwrap_or(la), r.or(l).unwrap_or(rz)),
        };
        (l.min(la), r.min(rz))
    }
}

/// The feet of the peak within the edges `lo..=hi` of the trace `y`.
fn base(y: &[f64], lo: usize, hi: usize) -> Base {
    let apex = (lo..=hi).fold(lo, |k, i| if y[i] > y[k] { i } else { k });
    let around = Around::new(y, lo, hi, y[apex]);
    let reach = REACH * around.noise;
    let (mut from, mut to) = (lo, hi);
    let (mut left, mut right) = around.beside(from, to);
    for _ in 0..ROUNDS {
        let w = (to - from).max(1) as f64;
        let low =
            |i: usize| around.mean(i) <= left + (right - left) * (i - from) as f64 / w + reach;
        let a = (from..apex).rev().find(|&i| low(i)).unwrap_or(from);
        let z = (apex + 1..=to).find(|&i| low(i)).unwrap_or(to);
        if (a, z) == (from, to) {
            break;
        }
        (from, to) = (a, z);
        (left, right) = around.beside(from, to);
    }
    Base {
        from,
        to,
        left,
        right,
    }
}

/// Area (counts x seconds) of the peak within the edges `lo..=hi` of `y` above its base; `rt` (minutes) is aligned with `y`. Signed, so that the noise
/// cancels, and never below 0.
pub(crate) fn area(rt: &[f64], y: &[f64], (lo, hi): (usize, usize), dt: f64) -> f64 {
    let b = base(y, lo, hi);
    let t = &rt[b.from..=b.to];
    let span = t[t.len() - 1] - t[0];
    let over: Vec<f64> = t
        .iter()
        .zip(&y[b.from..=b.to])
        .map(|(x, v)| {
            let share = if span > 0.0 { (x - t[0]) / span } else { 0.0 };
            v - (b.left + (b.right - b.left) * share)
        })
        .collect();
    trapezoid(t, &over, dt).max(0.0)
}

#[cfg(test)]
#[path = "peak_base_tests.rs"]
mod tests;
