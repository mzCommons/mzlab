//! The parts of a jagged peak: `peak1d::whole` gives each peak its real limits, `once` keeps one of the candidates that are the same peak.

use mzlab_core::peak1d::Found;

/// `v`, highest first, without the peaks whose apex is inside the limits of a higher one: the parts of one jagged peak.
pub(super) fn once(v: Vec<Found>, max: usize) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for f in v {
        if out.len() == max {
            break;
        }
        // two touching peaks share their valley, so the limits themselves are outside
        if !(out.iter()).any(|o| o.left < f.apex_rt && f.apex_rt < o.right) {
            out.push(f);
        }
    }
    out
}
