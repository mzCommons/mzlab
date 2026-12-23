//! The MS2 scans of a row that belong to an isomer. Two isomers whose peaks overlap both hold the scan at the apex of the intense one, and the best scan of the two
//! rows would be the same: each scan goes to the nearest apex (the rule of `ms2own::row_of_scan`), here for the callers that start from the row.

use crate::ms2own::{Found, ONE_ION};
use crate::norm::measured;
use crate::sortc::SortC;
use crate::table::{Aligned, CELL_DETECTED};
use mzlab_core::idxread::{Index, ReadAt};

/// The rows of a table in m/z order, to find those of one ion.
pub(crate) struct Isomers<'a> {
    t: &'a Aligned,
    by_mz: Vec<(f64, usize)>,
}

impl<'a> Isomers<'a> {
    pub fn of(t: &'a Aligned) -> Isomers<'a> {
        Isomers::with(t, |_| true)
    }

    /// For row `r` only.
    pub fn of_row(t: &'a Aligned, r: usize) -> Isomers<'a> {
        Isomers::with(t, |mz| (mz - t.mz[r]).abs() <= ONE_ION * t.mz[r])
    }

    fn with(t: &'a Aligned, keep: impl Fn(f64) -> bool) -> Isomers<'a> {
        let mut by_mz: Vec<(f64, usize)> = (t.mz.iter().copied().zip(0..))
            .filter(|x| keep(x.0))
            .collect();
        by_mz.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        Isomers { t, by_mz }
    }

    /// The apex of row `r` in file `k`: its own when the peak was detected there, else that of the row.
    fn apex(&self, r: usize, k: usize) -> f64 {
        let c = self.t.cell(r, k);
        match self.t.state[c] == CELL_DETECTED && self.t.apex_rt[c].is_finite() {
            true => f64::from(self.t.apex_rt[c]),
            false => self.t.rt[r],
        }
    }

    /// The scans of `found` (row `r`, file `k`) that no isomer with a peak there takes. When none is left the row has no scan of its own (`own` false).
    pub fn own<R: ReadAt>(&self, index: &Index<R>, r: usize, k: usize, found: Found) -> Found {
        let (t, mz) = (self.t, self.t.mz[r]);
        if !found.own || t.meta.len() != t.len() {
            return found;
        }
        let from = self.by_mz.partition_point(|x| x.0 < mz - ONE_ION * mz);
        let rivals: Vec<(usize, f64)> = self.by_mz[from..]
            .iter()
            .take_while(|x| x.0 <= mz + ONE_ION * mz)
            .filter(|x| x.1 != r && measured(t, x.1, k).is_some_and(|a| a > 0.0))
            .map(|x| (x.1, self.apex(x.1, k)))
            .collect();
        if rivals.is_empty() {
            return found;
        }
        let apex = self.apex(r, k);
        let mine = |g: &u32| {
            let rt = index.scans[*g as usize].rt;
            let far = (rt - apex).abs();
            !rivals.iter().any(|&(q, at)| {
                let (lo, hi) = (f64::from(t.meta.rt_lo[q]), f64::from(t.meta.rt_hi[q]));
                let d = (rt - at).abs();
                (lo..=hi).contains(&rt) && (d < far || (d == far && q < r))
            })
        };
        let scans: Vec<u32> = found.scans.iter().copied().filter(mine).collect();
        match scans.is_empty() {
            true => Found {
                own: false,
                ..found
            },
            false => Found { scans, own: true },
        }
    }
}
