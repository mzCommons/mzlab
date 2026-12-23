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

/// The background at the limits `a` and `z`: the median beside each one, never above the signal at the limit (a neighbour is not background). A side
/// where the file ends takes the background of the other.
fn beside(y: &[f64], a: usize, z: usize) -> (f64, f64) {
    let of = |s: &[f64]| (s.len() >= FEWEST).then(|| median(&mut s.to_vec()));
    let l = of(&y[a.saturating_sub(BESIDE)..a]);
    let r = of(&y[z + 1..(z + 1 + BESIDE).min(y.len())]);
    let (la, rz) = (mean_around(y, a), mean_around(y, z));
    let (l, r) = match (l, r) {
        (None, None) => (la.min(rz), la.min(rz)),
        _ => (l.or(r).unwrap_or(la), r.or(l).unwrap_or(rz)),
    };
    (l.min(la), r.min(rz))
}

/// The feet of the peak within the edges `lo..=hi` of the trace `y`.
fn base(y: &[f64], lo: usize, hi: usize) -> Base {
    let apex = (lo..=hi).fold(lo, |k, i| if y[i] > y[k] { i } else { k });
    let reach = REACH * noise(&y[lo.saturating_sub(FLANK)..(hi + 1 + FLANK).min(y.len())]);
    let (mut from, mut to) = (lo, hi);
    let (mut left, mut right) = beside(y, from, to);
    for _ in 0..ROUNDS {
        let w = (to - from).max(1) as f64;
        let low =
            |i: usize| mean_around(y, i) <= left + (right - left) * (i - from) as f64 / w + reach;
        let a = (from..apex).rev().find(|&i| low(i)).unwrap_or(from);
        let z = (apex + 1..=to).find(|&i| low(i)).unwrap_or(to);
        if (a, z) == (from, to) {
            break;
        }
        (from, to) = (a, z);
        (left, right) = beside(y, from, to);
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
