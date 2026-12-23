//! Where the parent of a series is in the aligned table. Its ion can be the reference ion of a row or, when it breaks up in the source and its fragment is
//! stronger, a member of the row of that fragment. Every step that needs the row of the parent asks here, so that they agree on it.

use super::graph::HYPOTHESIS_RT;
use crate::table::{Aligned, CELL_DETECTED, ROLE_ISOTOPE};

/// A place of the ion of the parent: the row, the retention time of the ion and, when it is a member of the row, its own m/z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub row: usize,
    pub rt: f64,
    pub member_mz: Option<f64>,
}

/// The places of the ion within `tol` (Da) of `mz` and, with `rt`, within 0.3 min of it, in the order of the rows. Only the best kind is given: a row with a
/// peak in the files `t0` before one absent from them, then a reference ion before a member. An isotope peak is never the parent.
pub fn places(t: &Aligned, mz: f64, tol: f64, rt: Option<f64>, t0: &[usize]) -> Vec<Place> {
    let fits = |m: f64, at: f64| {
        (m - mz).abs() <= tol && rt.is_none_or(|rt| (at - rt).abs() <= HYPOTHESIS_RT)
    };
    let in_t0 = |r: usize| {
        t0.iter()
            .any(|&k| t.state.get(r * t.n_files + k) == Some(&CELL_DETECTED))
    };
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
    all.into_iter().filter(|p| Some(kind(p)) == best).collect()
}

/// The files of a t0 among `minutes` (time 0; a control has no time).
pub fn t0_files(minutes: &[f64]) -> Vec<usize> {
    (0..minutes.len()).filter(|&k| minutes[k] == 0.0).collect()
}

#[cfg(test)]
#[path = "parent_at_tests.rs"]
mod tests;
