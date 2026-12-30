//! Where the parent of a series is in the aligned table. Its ion can be the reference ion of a row or, when it breaks up in the source and its fragment is
//! stronger, a member of the row of that fragment. Every step that needs the row of the parent asks here, so that they agree on it.

use super::graph::HYPOTHESIS_RT;
use crate::table::{Aligned, CELL_DETECTED, ROLE_ISOTOPE};

/// How many times weaker than another row of the same mass, in the files of time zero, a row must be to be only a trace beside the parent.
const TRACE: f64 = 10.0;
/// Two rows have the same mass when both fit one 5 ppm window. Wider windows (unit resolution) hold distinct ions, which are never compared by area.
const SAME_MASS: f64 = 1e-5;

/// A place of the ion of the parent: the row, the retention time of the ion and, when it is a member of the row, its own m/z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub row: usize,
    pub rt: f64,
    pub member_mz: Option<f64>,
}

/// The places of the ion within `tol` (Da) of `mz` and, with `rt`, within 0.3 min of it, in the order of the rows. Only the best kind is given: a row with a
/// peak in the files `t0` before one absent from them, then a reference ion before a member. An isotope peak is never the parent.
/// When all the others are traces (`TRACE`: a split peak, a tail, an isomer) of one row of the same mass, only that row is given, so that no step takes a
/// trace for the parent.
pub fn places(t: &Aligned, mz: f64, tol: f64, rt: Option<f64>, t0: &[usize]) -> Vec<Place> {
    let fits = |m: f64, at: f64| {
        (m - mz).abs() <= tol && rt.is_none_or(|rt| (at - rt).abs() <= HYPOTHESIS_RT)
    };
    let in_t0 = |r: usize| detected_indices(t, r, t0).next().is_some();
    let place = |r: usize| {
        if fits(t.mz[r], t.rt[r]) {
            return Some(Place {
                row: r,
                rt: t.rt[r],
                member_mz: None,
            });
        }
        t.members(r)
            .filter(|&k| t.member_role[k] != ROLE_ISOTOPE)
            .filter(|&k| fits(t.member_mz[k], f64::from(t.member_rt[k])))
            .min_by(|&a, &b| {
                let off = |k: usize| (t.member_mz[k] - mz).abs();
                off(a).total_cmp(&off(b))
            })
            .map(|k| Place {
                row: r,
                rt: f64::from(t.member_rt[k]),
                member_mz: Some(t.member_mz[k]),
            })
    };
    let kind = |p: &Place| (!in_t0(p.row), p.member_mz.is_some());
    let all: Vec<Place> = (0..t.len()).filter_map(place).collect();
    let best = all.iter().map(kind).min();
    let mut found: Vec<Place> = all.into_iter().filter(|p| Some(kind(p)) == best).collect();
    if let Some(k) = dominant(t, &found, t0) {
        found = vec![found[k]];
    }
    found
}

/// The candidate of which all the others are traces. Members are not compared: they have no area of their own.
fn dominant(t: &Aligned, found: &[Place], t0: &[usize]) -> Option<usize> {
    if found.iter().any(|p| p.member_mz.is_some()) {
        return None;
    }
    let area = |p: &Place| start(t, p.row, t0);
    let k = (0..found.len()).max_by(|&a, &b| area(&found[a]).total_cmp(&area(&found[b])))?;
    let (m, top) = (t.mz[found[k].row], area(&found[k]));
    let trace = |p: &Place| area(p) * TRACE <= top && (t.mz[p.row] - m).abs() <= m * SAME_MASS;
    let all = found.iter().enumerate().all(|(i, p)| i == k || trace(p));
    (top > 0.0 && all).then_some(k)
}

// Check the file before flattening so a stale baseline cannot point into another row.
fn detected_indices<'a>(
    t: &'a Aligned,
    row: usize,
    t0: &'a [usize],
) -> impl Iterator<Item = usize> + 'a {
    t0.iter()
        .copied()
        .filter(|&file| file < t.n_files)
        .map(move |file| row * t.n_files + file)
        .filter(|&i| t.state.get(i) == Some(&CELL_DETECTED))
}

/// The largest usable area detected for a row in the files `t0`; 0 without one.
pub fn start(t: &Aligned, row: usize, t0: &[usize]) -> f64 {
    detected_indices(t, row, t0)
        .filter_map(|i| t.area.get(i).copied())
        .filter(|a| a.is_finite())
        .fold(0.0, f64::max)
}

/// The files of a t0 among `minutes` (time 0; a control has no time).
pub fn t0_files(minutes: &[f64]) -> Vec<usize> {
    (0..minutes.len()).filter(|&k| minutes[k] == 0.0).collect()
}

#[cfg(test)]
#[path = "parent_at_tests.rs"]
mod tests;
