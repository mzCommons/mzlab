//! One decision for all the samples: where two peaks touch, the depth of the valley changes a little from one injection to the next, so taken alone one
//! sample ends the peak at the valley and the next one takes both peaks. When at least as many samples end it there as go past it, all of them end it
//! there. The opposite never happens: a valley that a sample shows stays its limit.

use super::traces::Channel;
use crate::sortc::SortC;
use mzlab_core::peak1d::{self, Found};
use mzlab_core::peakq_lr::near_idx;

/// Of the height: a limit this far over the lowest level of the trace is a valley between two peaks, a lower one is the end of the peak.
const HIGH: f64 = 0.1;
/// Times the noise the level of a valley has to be.
const SURE: f64 = 4.0;

fn median(v: impl Iterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<f64> = v.collect();
    v.sortc_by(|a, b| a.total_cmp(b));
    v.get(v.len() / 2).copied()
}

/// Whether a limit at the point `i` is a valley: a second peak touches there.
fn valley(f: &Found, ys: &[f64], i: usize) -> bool {
    let mut low = ys.to_vec();
    low.sortc_by(|a, b| a.total_cmp(b));
    let level = ys[i] - low[low.len() / 20];
    i > 0 && i + 1 < ys.len() && level >= f.height * HIGH.max(SURE / f.snr)
}

/// Ends at the common valley the peaks of one row (one for each sample that has it) that go past it. `keep`: the RT tolerance and the smoothing of the search.
pub(super) fn agree(peaks: &mut [(&Channel, &mut Found)], keep: (f64, usize)) {
    let Some(at) = median(peaks.iter().map(|(_, f)| f.apex_rt)) else {
        return;
    };
    let reach = median(peaks.iter().map(|(_, f)| f.fwhm / 120.0)).unwrap_or(0.0);
    // a sample where another peak of the window is the highest has other valleys
    let mut peaks: Vec<_> = (peaks.iter_mut())
        .filter(|(_, f)| (f.apex_rt - at).abs() <= 2.0 * reach)
        .collect();
    let ys: Vec<Vec<f64>> = (peaks.iter())
        .map(|(c, _)| peak1d::smooth(&c.y, 3))
        .collect();
    for up in [false, true] {
        let side: Vec<(f64, bool)> = (peaks.iter().zip(&ys))
            .map(|((c, f), ys)| {
                let at = if up { f.right } else { f.left };
                let i = near_idx(&c.t, at);
                ((at - f.apex_rt).abs(), valley(f, ys, i))
            })
            .collect();
        let Some(far) = median(side.iter().filter(|s| s.1).map(|s| s.0)) else {
            continue;
        };
        let past = |s: &(f64, bool)| s.0 > far + reach;
        let here = |s: &(f64, bool)| s.1 && (s.0 - far).abs() <= reach;
        let count = |g: &dyn Fn(&(f64, bool)) -> bool| side.iter().filter(|s| g(s)).count();
        if count(&here) < count(&past).max(2) {
            continue;
        }
        for (((c, f), ys), s) in peaks.iter_mut().zip(&ys).zip(&side) {
            if !past(s) {
                continue;
            }
            let goal = if up { f.apex_rt + far } else { f.apex_rt - far };
            let off = |i: &usize| (c.t[*i] - goal).abs();
            // its own lowest point there, or the common place on a shoulder that never goes down
            let dip = |i: &usize| off(i) <= reach && ys[*i] <= ys[*i - 1] && ys[*i] <= ys[*i + 1];
            let i = (1..ys.len() - 1)
                .filter(dip)
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .unwrap_or(near_idx(&c.t, goal));
            if !valley(f, ys, i) {
                continue;
            }
            let at = |t: f64| near_idx(&c.t, t);
            let ends = if up {
                (at(f.left), i)
            } else {
                (i, at(f.right))
            };
            peak1d::cut(&c.t, &c.y, &peak1d::auto(&c.t, &c.y), ends, keep, f);
        }
    }
}
