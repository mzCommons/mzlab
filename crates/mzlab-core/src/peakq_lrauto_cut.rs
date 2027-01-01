//! A peak of the automatic integration cut in two at a point, as if its valley there had passed the rule of the depth, and the ends of a stretch whose
//! line runs over the trace brought in.

use super::{clamp, measure, Base, End, Ends, LrAuto, LrAutoParams, LrAutoPeak, Split, Trace};

/// A stretch with more under its line than above it: the line runs over the trace on a side of the apex (from a high valley to the far end of a long
/// tail, or the shared line of a group on a curved baseline). Its ends move in until the line lies under the trace, each to the point of the lowest
/// slope seen from the other end; a valley shared with a neighbour moves only when the other end was not enough. `None`: nothing stands above that line
/// with the points and the S/N of the integration, so no peak.
pub(super) fn trim(
    t: &Trace,
    (mut lo, mut end_lo, mut hi, mut end_hi): Ends,
    (mut left, mut right): Base,
    apex: usize,
    p: &LrAutoParams,
) -> Option<LrAutoPeak> {
    let (rt, y) = (t.rt, t.y);
    // a new end is on the trace
    let on = |i: usize| clamp(y[i], y[i], t.floor);
    for shared in [false, true] {
        loop {
            let (x0, x1, y0, y1) = (rt[lo], rt[hi], left.0, right.0);
            let under = |i: usize| y[i] < y0 + (y1 - y0) * (rt[i] - x0) / (x1 - x0);
            if (shared || end_hi != End::Valley) && (apex + 1..=hi).any(under) {
                let slope = |j: usize| (y[j] - y0) / (rt[j] - x0);
                let j = (apex + 1..hi).fold(hi, |m, j| if slope(j) < slope(m) { j } else { m });
                if j < hi {
                    (hi, end_hi, right) = (j, End::Background, on(j));
                    continue;
                }
            }
            if (shared || end_lo != End::Valley) && (lo..apex).any(under) {
                let slope = |j: usize| (y1 - y[j]) / (x1 - rt[j]);
                let j = (lo + 1..apex).fold(lo, |m, j| if slope(j) > slope(m) { j } else { m });
                if j > lo {
                    (lo, end_lo, left) = (j, End::Background, on(j));
                    continue;
                }
            }
            break;
        }
        if hi + 1 < lo + p.min_pts.max(2) {
            return None;
        }
        let k = measure((rt, y), (lo, end_lo, hi, end_hi), (left, right), apex);
        if k.area > k.below {
            return (k.height >= p.snr * t.noise).then_some(k);
        }
    }
    None
}

impl LrAuto {
    /// Cuts the peak `k` at the point `i` with the split mode of the integration. `ys`: the trace smoothed on a few points. `false`, and nothing changes,
    /// when a part would not pass the S/N and the points that the integration asks.
    pub fn cut(&mut self, rt: &[f64], y: &[f64], ys: &[f64], k: usize, i: usize) -> bool {
        let p = self.peaks[k];
        let points = self.params.min_pts.max(2);
        if i < p.lo + points || p.hi < i + points {
            return false;
        }
        let low = crate::baseline::floor(y);
        let level = match self.params.split {
            Split::Drop => {
                p.base_lo + (p.base_hi - p.base_lo) * (rt[i] - rt[p.lo]) / (rt[p.hi] - rt[p.lo])
            }
            Split::Valley => ys[i],
        };
        let at = clamp(level, y[i], low);
        let top =
            |a: usize, b: usize| (a + 1..b).fold(a + 1, |m, j| if ys[j] > ys[m] { j } else { m });
        let part = |ends, base, apex| {
            let mut q = measure((rt, y), ends, base, apex);
            q.sn = q.height / self.noise;
            q
        };
        let (first, last) = ((p.base_lo, p.clamp_lo), (p.base_hi, p.clamp_hi));
        // the part that holds the apex keeps it
        let own = |a: usize, b: usize| {
            if a < p.apex && p.apex < b {
                p.apex
            } else {
                top(a, b)
            }
        };
        let two = [
            part((p.lo, p.end_lo, i, End::Valley), (first, at), own(p.lo, i)),
            part((i, End::Valley, p.hi, p.end_hi), (at, last), own(i, p.hi)),
        ];
        if two.iter().any(|q| q.sn < self.params.snr) {
            return false;
        }
        self.peaks.splice(k..=k, two);
        true
    }
}
