//! The samples of a row end two touching peaks at the same valley (`mzlab_core::samevalley`).

use super::traces::Channel;
use crate::sortc::SortC;
use mzlab_core::peak1d::{self, Found};
use mzlab_core::peakq_lr::near_idx;
use mzlab_core::samevalley::{centre, common, dip, past, Limit};

/// Of the height: a limit this far over the lowest level of the trace is a valley between two peaks, a lower one is the end of the peak.
const HIGH: f64 = 0.1;
/// Times the noise the level of a valley has to be.
const SURE: f64 = 4.0;

/// Whether a limit at the point `i` is a valley: a second peak touches there.
fn valley(f: &Found, ys: &[f64], i: usize) -> bool {
    let mut low = ys.to_vec();
    low.sortc_by(|a, b| a.total_cmp(b));
    let level = ys[i] - low[low.len() / 20];
    i > 0 && i + 1 < ys.len() && level >= f.height * HIGH.max(SURE / f.snr)
}

/// Ends at the common valley the peaks of one row (one for each sample that has it) that go past it. `keep`: the RT tolerance and the smoothing of the search.
pub(super) fn agree(peaks: &mut [(&Channel, &mut Found)], keep: (f64, usize)) {
    let tops: Vec<(f64, f64)> = (peaks.iter())
        .map(|(_, f)| (f.apex_rt, f.fwhm / 60.0))
        .collect();
    let Some((at, reach)) = centre(&tops) else {
        return;
    };
    // a sample where another peak of the window is the highest has other valleys
    let mut peaks: Vec<_> = (peaks.iter_mut())
        .filter(|(_, f)| (f.apex_rt - at).abs() <= 2.0 * reach)
        .map(|(c, f)| (peak1d::smooth(&c.y, 3), c, f))
        .collect();
    for up in [false, true] {
        let limits: Vec<Limit> = (peaks.iter())
            .map(|(ys, c, f)| {
                let at = if up { f.right } else { f.left };
                ((at - f.apex_rt).abs(), valley(f, ys, near_idx(&c.t, at)))
            })
            .collect();
        let Some(far) = common(&limits, reach, tops.len()) else {
            continue;
        };
        for ((ys, c, f), l) in peaks.iter_mut().zip(&limits) {
            let goal = if up { f.apex_rt + far } else { f.apex_rt - far };
            let i = dip(&c.t, ys, goal, reach);
            if !past(l, far, reach) || !valley(f, ys, i) {
                continue;
            }
            let ends = if up {
                (near_idx(&c.t, f.left), i)
            } else {
                (i, near_idx(&c.t, f.right))
            };
            peak1d::cut(&c.t, &c.y, &peak1d::auto(&c.t, &c.y), ends, keep, f);
        }
    }
}
