//! The top of a saturated peak. On a time-of-flight detector the m/z of an ion can climb by several ppm while the signal is clipped, past the
//! width of a channel: the points of the top fall in other channels, too short to make a peak, and only the tail stays. Here, for such a peak,
//! the whole peak takes the m/z of its own flanks before the channels are cut. The intensities do not change.

use mzlab_core::error::Result;

use super::{Slab, CHANNEL_PPM};
use crate::channels::{segments, stitch};
use crate::sortc;
use crate::trace_base::{filled, reserve};
use crate::trace_params::Params;

/// A peak is looked at when its apex is this many times the lowest height of a row: a weaker one cannot clip a detector.
const STRONG: f64 = 20.0;
/// Half width of the m/z window that holds one peak, and the largest step of its m/z from one scan to the next.
const WINDOW: f64 = 40e-6;
const STEP: f64 = 25e-6;
/// The top is the points from this share of the apex; the flanks are those below it, down to `FOOT` of the apex.
const TOP: f64 = 0.15;
const FOOT: f64 = 0.01;
/// A signal that rises again by this factor, after falling under `VALLEY` of the apex, is another peak: a clipped top wobbles more than that.
const RISE: f64 = 1.25;
const VALLEY: f64 = 0.5;
/// Points of each side that give its m/z, and the longest half peak, in scans.
const FLANK: usize = 3;
const REACH: usize = 150;
/// Both flanks agree within this (times `mz_scale`), and the top is farther than `OFF` from them: more than the width of a channel.
const AGREE: f64 = 8e-6;
const OFF: f64 = 6e-6;
/// The share of the apex from which a point counts as high.
const HIGH: f64 = 0.25;
/// A trace with this share of the signal of a peak is the peak.
const WHOLE: f64 = 0.9;

/// Moves the peaks with a clipped top onto the m/z of their flanks and puts the slab back in m/z order.
pub(super) fn snap(slab: &mut Slab, p: &Params) -> Result<()> {
    if p.axis.is_da() {
        return Ok(());
    }
    let moved = moves(slab, p)?;
    if moved.is_empty() {
        return Ok(());
    }
    for &(i, mz) in &moved {
        slab.mz[i as usize] = mz;
    }
    let n = slab.mz.len();
    let mut order: Vec<u32> = Vec::new();
    reserve(&mut order, n)?;
    order.extend(0..n as u32);
    sortc::by(&mut order, |&a, &b| {
        slab.mz[a as usize]
            .total_cmp(&slab.mz[b as usize])
            .then(a.cmp(&b))
    });
    let mz = pick(&slab.mz, &order)?;
    let it = pick(&slab.it, &order)?;
    let pos = pick(&slab.pos, &order)?;
    (slab.mz, slab.it, slab.pos) = (mz, it, pos);
    Ok(())
}

fn pick<T: Copy>(v: &[T], order: &[u32]) -> Result<Vec<T>> {
    let mut out = Vec::new();
    reserve(&mut out, order.len())?;
    out.extend(order.iter().map(|&i| v[i as usize]));
    Ok(out)
}

fn collect_seeds(it: &[f64], least: f64) -> Result<Vec<u32>> {
    let mut seeds: Vec<u32> = Vec::new();
    for (i, &y) in it.iter().enumerate() {
        if y >= least {
            if seeds.len() == seeds.capacity() {
                let extra = seeds.capacity().max(64);
                reserve(&mut seeds, extra)?;
            }
            seeds.push(i as u32);
        }
    }
    sortc::by(&mut seeds, |&a, &b| {
        it[b as usize].total_cmp(&it[a as usize]).then(a.cmp(&b))
    });
    Ok(seeds)
}

/// The new m/z of the points of the peaks with a clipped top, strongest peaks first; each point is looked at once.
fn moves(slab: &Slab, p: &Params) -> Result<Vec<(u32, f64)>> {
    let seeds = collect_seeds(&slab.it, STRONG * p.min_height)?;
    if seeds.is_empty() {
        return Ok(Vec::new());
    }
    let mut used = filled(slab.it.len(), false)?;
    let mut near: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    for &seed in &seeds {
        let seed = seed as usize;
        if used[seed] {
            continue;
        }
        let m = slab.mz[seed];
        let lo = slab.mz.partition_point(|&x| x < m * (1.0 - WINDOW));
        let hi = slab.mz.partition_point(|&x| x <= m * (1.0 + WINDOW));
        near.clear();
        reserve(&mut near, hi - lo)?;
        near.extend(lo as u32..hi as u32);
        sortc::by(&mut near, |&a, &b| {
            slab.pos[a as usize]
                .cmp(&slab.pos[b as usize])
                .then(a.cmp(&b))
        });
        let left = walk(slab, (&near, &used), seed, -1, p);
        let right = walk(slab, (&near, &used), seed, 1, p);
        for &i in left.iter().chain(&right).chain([&(seed as u32)]) {
            // the second maxima of a clipped profile are the same peak
            let (s, y) = (slab.pos[i as usize], slab.it[i as usize]);
            for &j in at(slab, &near, s) {
                if slab.it[j as usize] <= y {
                    used[j as usize] = true;
                }
            }
            used[i as usize] = true;
        }
        // a peak comes down on both sides: a steady background does not
        let falls = |side: &[u32]| {
            side.iter()
                .any(|&i| slab.it[i as usize] < VALLEY * slab.it[seed])
        };
        if !falls(&left) || !falls(&right) {
            continue;
        }
        let top = TOP * slab.it[seed];
        let (Some(l), Some(r)) = (flank(slab, &left, top), flank(slab, &right, top)) else {
            continue;
        };
        if (l.0 / l.1 - r.0 / r.1).abs() > AGREE * p.mz_scale * m {
            continue;
        }
        let mz = (l.0 + r.0) / (l.1 + r.1);
        // a clipped top: the high points are off to one side, farther than the width of a channel
        let chain = || left.iter().chain(&right).map(|&i| i as usize).chain([seed]);
        let high = HIGH * slab.it[seed];
        if !chain().any(|i| slab.it[i] >= high && (slab.mz[i] - mz).abs() > OFF * p.mz_scale * mz) {
            continue;
        }
        let peak: Vec<usize> = chain().collect();
        if !broken(slab, &peak, p)? {
            continue;
        }
        // the whole peak, so that no flank is left in a channel of its own
        for &i in &peak {
            if out.len() == out.capacity() {
                let extra = out.capacity().max(64);
                reserve(&mut out, extra)?;
            }
            out.push((i as u32, mz));
        }
    }
    Ok(out)
}

/// Whether the channels lose the top of `peak` (its points): neither grid makes of them one trace that holds the apex and most of the signal.
/// A peak that the channels already keep whole is not touched.
fn broken(slab: &Slab, peak: &[usize], p: &Params) -> Result<bool> {
    let mut own = peak.to_vec();
    sortc::by(&mut own, |&a, &b| slab.mz[a].total_cmp(&slab.mz[b]));
    let mz: Vec<f64> = own.iter().map(|&i| slab.mz[i]).collect();
    let it: Vec<f64> = own.iter().map(|&i| slab.it[i]).collect();
    let pos: Vec<u32> = own.iter().map(|&i| slab.pos[i]).collect();
    let den = libm::log1p(CHANNEL_PPM * p.mz_scale);
    let lmz: Vec<f64> = mz.iter().map(|&m| p.axis.coord(m, den)).collect();
    let apex = it.iter().fold(0.0f64, |m, &y| m.max(y));
    let most = WHOLE * it.iter().sum::<f64>();
    for shift in [0.0, 0.5] {
        let mut segs = Vec::new();
        segments(&lmz, &mz, &it, &pos, shift, p, &mut segs)?;
        if stitch(segs, p)?
            .iter()
            .any(|s| s.mx >= apex && s.tot >= most)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The points of the window in scan `s`.
fn at<'a>(slab: &Slab, near: &'a [u32], s: u32) -> &'a [u32] {
    let a = near.partition_point(|&i| slab.pos[i as usize] < s);
    let n = near[a..].partition_point(|&i| slab.pos[i as usize] == s);
    &near[a..a + n]
}

/// The points of the peak on one side of its apex, nearest first: in each scan the strongest one within `STEP` of the last, until the signal ends,
/// falls to the foot or rises again.
fn walk(
    slab: &Slab,
    (near, used): (&[u32], &[bool]),
    seed: usize,
    dir: i64,
    p: &Params,
) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut mz, mut last) = (slab.mz[seed], slab.it[seed]);
    let (apex, mut missed) = (slab.it[seed], 0u32);
    let mut s = i64::from(slab.pos[seed]);
    for _ in 0..REACH {
        s += dir;
        let Ok(scan) = u32::try_from(s) else { break };
        let best = at(slab, near, scan)
            .iter()
            .filter(|&&i| !used[i as usize])
            .filter(|&&i| (slab.mz[i as usize] - mz).abs() <= STEP * p.mz_scale * mz)
            .fold(None::<u32>, |b, &i| match b {
                Some(b) if slab.it[b as usize] >= slab.it[i as usize] => Some(b),
                _ => Some(i),
            });
        let Some(i) = best else {
            missed += 1;
            if missed > p.max_gap {
                break;
            }
            continue;
        };
        let y = slab.it[i as usize];
        if (y > RISE * last && last < VALLEY * apex) || y < FOOT * apex {
            break;
        }
        (mz, last, missed) = (slab.mz[i as usize], y, 0);
        out.push(i);
    }
    out
}

/// (sum of intensity x m/z, sum of intensity) of the first points below the top on one side, or of its last point when the trace starts or
/// ends high; `None` when the side has no point.
fn flank(slab: &Slab, side: &[u32], top: f64) -> Option<(f64, f64)> {
    let low = |i: &&u32| slab.it[**i as usize] < top;
    let mut outer: Vec<u32> = side.iter().filter(low).take(FLANK).copied().collect();
    if outer.is_empty() {
        outer.extend(side.last());
    }
    let mut sum = (0.0f64, 0.0f64);
    for i in outer.iter().map(|&i| i as usize) {
        sum.0 += slab.it[i] * slab.mz[i];
        sum.1 += slab.it[i];
    }
    (sum.1 > 0.0).then_some(sum)
}

#[cfg(test)]
#[path = "topsnap_tests.rs"]
mod tests;
