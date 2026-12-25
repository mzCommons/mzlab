//! The whole peak of a jagged trace. The limits of `peak1d::find_peak` stop at the first ripple of a flank, so on a counting trace with many points they
//! keep a part of the peak, a different one in every injection. The limits, the area and the width come here from the automatic integration of the
//! Data view, `peak table --auto` and `quant ion-ratio` (`lr_auto_integrate`); a peak too weak or too narrow for it keeps those of `find_peak`.

use super::traces::Channel;
use mzlab_core::peak1d::{smooth, Found};
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams, LrAutoPeak};

/// The peaks of the automatic integration of the channel.
pub(super) fn auto(c: &Channel) -> Vec<LrAutoPeak> {
    let (Some(a), Some(b)) = (c.t.first(), c.t.last()) else {
        return Vec::new();
    };
    lr_auto_integrate(&c.t, &c.y, *a, *b, LrAutoParams::default()).peaks
}

/// Gives `f` the limits, the area (counts x s) and the FWHM of the peak of `auto` that holds its apex; apex, height, S/N and points stay. The top of that
/// peak must be inside `span`, where the apex was searched: else `f` is the flank of a neighbour, whose area is not the one of the row.
pub(super) fn widen(
    c: &Channel,
    auto: &[LrAutoPeak],
    span: (f64, f64),
    smooth_k: usize,
    f: &mut Found,
) {
    let holds = |p: &&LrAutoPeak| {
        c.t[p.lo] <= f.apex_rt
            && f.apex_rt <= c.t[p.hi]
            && span.0 <= c.t[p.apex]
            && c.t[p.apex] <= span.1
    };
    let Some(p) = auto.iter().find(holds).filter(|p| p.area > 0.0) else {
        return;
    };
    (f.left, f.right, f.area) = (c.t[p.lo], c.t[p.hi], p.area * 60.0);
    let ys = smooth(&c.y, smooth_k);
    let Some(ia) = c.t.iter().position(|t| *t == f.apex_rt) else {
        return;
    };
    let half = ys[ia] - f.height / 2.0;
    let over: Vec<usize> = (p.lo..=p.hi).filter(|&i| ys[i] >= half).collect();
    if let [a, .., b] = over[..] {
        let cross = |i: usize, o: usize| match ys.get(o) {
            Some(&y) if y < half => c.t[i] + (ys[i] - half) / (ys[i] - y) * (c.t[o] - c.t[i]),
            _ => c.t[i],
        };
        f.fwhm = (cross(b, b + 1) - cross(a, a.wrapping_sub(1))) * 60.0;
    }
}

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
