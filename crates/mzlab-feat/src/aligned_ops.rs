//! Queries and the byte layout of `Aligned`.

use crate::aligned::no_peak;
use crate::aligned::{Aligned, RowQ, CELL_DETECTED, CELL_FILLED, CELL_TARGETED};
use crate::axis::half;
use crate::table::ROLE_M;

#[cfg(test)]
#[path = "aligned_ops_tests.rs"]
mod aligned_ops_tests;

impl Aligned {
    /// Stable id of `row`: its 1-based position in the final order of the table (m/z, then RT, then position). It is the `id` of the exports and of `mzid/1`;
    /// it holds for one recipe and one set of inputs (the same bytes of the `.mzfeat`), not across recipes.
    pub fn id(&self, row: usize) -> u32 {
        row as u32 + 1
    }

    /// Row with the given `id` (None when out of range).
    pub fn row_of_id(&self, id: u32) -> Option<usize> {
        (id >= 1 && (id as usize) <= self.len()).then(|| id as usize - 1)
    }

    /// `(detected, targeted, filled)` cells of `row`; the rest of the files are `CELL_ABSENT`. Presence is read from `state`, never from `area > 0`.
    pub fn state_counts(&self, row: usize) -> (u16, u16, u16) {
        let cells = &self.state[row * self.n_files..(row + 1) * self.n_files];
        let n = |s: u8| cells.iter().filter(|&&c| c == s).count() as u16;
        (n(CELL_DETECTED), n(CELL_TARGETED), n(CELL_FILLED))
    }

    /// Whether the rows are in the order that defines the ids: m/z ascending, ties by RT ascending.
    pub fn is_id_ordered(&self) -> bool {
        let key = |i: usize| {
            (
                self.mz[i],
                self.q3.get(i).copied().unwrap_or(0.0),
                self.rt[i],
            )
        };
        (1..self.len()).all(|i| key(i - 1) <= key(i))
    }

    /// Copies the cells of row `r` of `src` to the end of `self` (columns only, not the members).
    pub(crate) fn push_cells(&mut self, src: &Aligned, r: usize) {
        let c = r * src.n_files..(r + 1) * src.n_files;
        self.area.extend_from_slice(&src.area[c.clone()]);
        self.height.extend_from_slice(&src.height[c.clone()]);
        self.apex_rt.extend_from_slice(&src.apex_rt[c.clone()]);
        self.width.extend_from_slice(&src.width[c.clone()]);
        self.push_left(src, c.clone());
        self.state.extend_from_slice(&src.state[c.clone()]);
        self.push_snr(src, c);
        if !src.q3.is_empty() {
            self.q3.push(src.q3[r]);
        }
        if !src.transition_polarity.is_empty() {
            self.transition_polarity.push(src.transition_polarity[r]);
        }
    }

    /// Copies row `r` of `src` to the end of `self` with all that follows a row; the block `tp/2` does not (it points at rows by their place).
    pub(crate) fn push_row(&mut self, src: &Aligned, r: usize) {
        self.mz.push(src.mz[r]);
        self.rt.push(src.rt[r]);
        self.push_cells(src, r);
        if !src.meta.is_empty() {
            self.meta.push(&src.meta.get(r));
        }
        if !src.ident.is_empty() {
            self.ident.neutral.push(src.ident.neutral[r]);
            self.ident.ion.push(src.ident.ion[r]);
            self.ident.src.push(src.ident.src[r]);
        }
        if !src.iso.is_empty() {
            self.iso.group.push(src.iso.group[r]);
            self.iso.charge.push(src.iso.charge[r]);
            self.iso.family.push(src.iso.family[r]);
        }
        if !src.band.is_empty() {
            self.band.push([src.band.lo[r], src.band.hi[r]]);
        }
        if !src.member_start.is_empty() {
            if self.member_start.is_empty() {
                self.member_start.push(0);
            }
            let m = src.members(r);
            self.member_mz.extend_from_slice(&src.member_mz[m.clone()]);
            self.member_rt.extend_from_slice(&src.member_rt[m.clone()]);
            self.member_role.extend_from_slice(&src.member_role[m]);
            self.member_start.push(self.member_mz.len() as u32);
        }
    }

    /// Whether a row has the m/z (within `ppm`, as reference ion or member) and the RT (within `rt_tol` minutes) of an ion.
    pub fn holds(&self, mz: f64, rt: f64, ppm: f64, rt_tol: f64) -> bool {
        self.rows_near(mz, ppm)
            .iter()
            .any(|&i| (self.rt[i] - rt).abs() <= rt_tol)
    }

    /// Appends the rows of `other`, a table of the same files in "per ion" mode (the slabs of an alignment, one after the other).
    pub fn append(&mut self, other: &Aligned) {
        debug_assert!(
            self.meta.is_empty() && other.meta.is_empty(),
            "the summaries are computed after the alignment"
        );
        self.mz.extend_from_slice(&other.mz);
        self.rt.extend_from_slice(&other.rt);
        if !self.transition_polarity.is_empty() || !other.transition_polarity.is_empty() {
            self.transition_polarity.resize(self.q3.len(), 0);
            self.transition_polarity
                .extend_from_slice(&other.transition_polarity);
            self.transition_polarity
                .resize(self.q3.len() + other.q3.len(), 0);
        }
        self.q3.extend_from_slice(&other.q3);
        self.area.extend_from_slice(&other.area);
        self.height.extend_from_slice(&other.height);
        self.apex_rt.extend_from_slice(&other.apex_rt);
        self.width.extend_from_slice(&other.width);
        self.push_left(other, 0..other.area.len());
        self.state.extend_from_slice(&other.state);
        self.push_snr(other, 0..other.area.len());
    }

    /// The same as `push_snr` for the starts of the windows.
    fn push_left(&mut self, src: &Aligned, c: std::ops::Range<usize>) {
        let before = self.area.len() - c.len();
        if (src.left.is_empty() && self.left.is_empty()) || (self.left.is_empty() && before > 0) {
            return;
        }
        if src.left.is_empty() {
            self.left.resize(before + c.len(), f32::NAN);
        } else {
            self.left.extend_from_slice(&src.left[c]);
        }
    }

    /// The window `row` was integrated over in `file` (min, in the times of the file): none without a peak or in an older table.
    pub fn window_of(&self, row: usize, file: usize) -> Option<(f64, f64)> {
        let c = self.cell(row, file);
        let (lo, width) = (f64::from(*self.left.get(c)?), f64::from(self.width[c]));
        let usable = !no_peak(self.state[c]) && lo.is_finite() && width.is_finite();
        usable.then_some((lo, lo + width))
    }

    /// Adds the S/N cells `c` (a range of cells) of `src` after the cells already pushed. The column follows the table that has rows: an empty one stays
    /// empty (off), a filled one gets NaN for cells of a table without it. Call it after `area` has grown.
    fn push_snr(&mut self, src: &Aligned, c: std::ops::Range<usize>) {
        let before = self.area.len() - c.len();
        if (src.snr.is_empty() && self.snr.is_empty()) || (self.snr.is_empty() && before > 0) {
            return;
        }
        if src.snr.is_empty() {
            self.snr.resize(before + c.len(), f32::NAN);
        } else {
            self.snr.extend_from_slice(&src.snr[c]);
        }
    }

    /// Appends the rows of `other` (a table of ions of the same files) that no row of `self` holds; returns how many. In "per family" mode the
    /// ion of the new row is its own member. Only the rows of `self` before the call count as holders (a weak ion held by an ion appended in this call
    /// is still appended, as it always was). The rows are looked up in an m/z order built once.
    pub fn append_unheld(&mut self, other: &Aligned, ppm: f64, rt_tol: f64) -> usize {
        let mut added = 0;
        let index = MzIndex::new(self);
        let new: Vec<usize> = (0..other.len())
            .filter(|&r| !index.holds(self, other.mz[r], other.rt[r], ppm, rt_tol))
            .collect();
        for r in new {
            self.mz.push(other.mz[r]);
            self.rt.push(other.rt[r]);
            self.push_cells(other, r);
            if !self.band.is_empty() {
                self.band.push([f64::NAN; 2]);
            }
            if !self.meta.is_empty() {
                self.meta.push(&if other.meta.len() == other.len() {
                    other.meta.get(r)
                } else {
                    RowQ::NONE
                });
            }
            if !self.member_start.is_empty() {
                self.member_mz.push(other.mz[r]);
                self.member_rt.push(other.rt[r] as f32);
                self.member_role.push(ROLE_M);
                self.member_start.push(self.member_mz.len() as u32);
            }
            added += 1;
        }
        added
    }

    /// Keeps the rows that at least `files` files detect and at least one does not: noise repeats in few files and a constant background is in all of
    /// them. The order of the files does not count, since it comes from their names and not from the times of the series.
    pub fn retain_recurring(&mut self, files: usize) {
        let nf = self.n_files;
        self.retain_rows(|t, r| {
            let cells = &t.state[r * nf..(r + 1) * nf];
            let on = cells.iter().filter(|&&c| c == CELL_DETECTED).count();
            on >= files && on < nf
        });
    }

    /// Keeps the rows whose RT is in `[lo, hi]` minutes (the order of the rows does not change).
    pub fn retain_rt(&mut self, lo: f64, hi: f64) {
        self.retain_rows(|t, r| t.rt[r] >= lo && t.rt[r] <= hi);
    }

    /// Keeps the rows for which `keep(table, row)` is true; the cells, the members and the summaries follow their row. In place, column by column.
    pub(crate) fn retain_rows(&mut self, keep: impl Fn(&Aligned, usize) -> bool) {
        let kept: Vec<u32> = (0..self.len())
            .filter(|&r| keep(self, r))
            .map(|r| r as u32)
            .collect();
        self.keep_rows(&kept);
    }

    /// Puts the rows in the order that defines the ids: m/z ascending, ties by RT, then by the order they had (stable). The cells and the members follow their row.
    pub fn sort_rows(&mut self) {
        if self.is_id_ordered() {
            return;
        }
        let mut order: Vec<u32> = (0..self.len() as u32).collect();
        crate::sortc::by(&mut order, |&a, &b| {
            let (a, b) = (a as usize, b as usize);
            let q3 = |i: usize| self.q3.get(i).copied().unwrap_or(0.0);
            self.mz[a]
                .total_cmp(&self.mz[b])
                .then(q3(a).total_cmp(&q3(b)))
                .then(self.rt[a].total_cmp(&self.rt[b]))
        });
        self.permute_rows(&order);
    }

    /// Rows with the reference ion or any member within `ppm` of `mz`, ascending (the way to find an ion that is not the reference of its family).
    pub fn rows_near(&self, mz: f64, ppm: f64) -> Vec<usize> {
        let tol = half(mz, ppm);
        (0..self.len())
            .filter(|&r| {
                (self.mz[r] - mz).abs() <= tol
                    || self
                        .members(r)
                        .any(|m| (self.member_mz[m] - mz).abs() <= tol)
            })
            .collect()
    }

    /// Bytes of the table in a fixed layout (little-endian, column by column): the input of the digest used to compare two runs.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(self.heap_bytes() + 32);
        b.extend_from_slice(&(self.len() as u64).to_le_bytes());
        b.extend_from_slice(&(self.n_files as u64).to_le_bytes());
        macro_rules! put {
            ($($c:ident),*) => { $( for v in &self.$c { b.extend_from_slice(&v.to_le_bytes()); } )* };
        }
        put!(
            mz,
            rt,
            area,
            height,
            apex_rt,
            width,
            member_start,
            member_mz,
            member_rt
        );
        b.extend_from_slice(&self.state);
        b.extend_from_slice(&self.member_role);
        let m = &self.meta;
        for v in [
            &m.rt_lo,
            &m.rt_hi,
            &m.q_shape,
            &m.q_snr,
            &m.q_fwhm,
            &m.iso_m1,
            &m.ms2_purity,
        ] {
            for x in v {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        b.extend(m.charge.iter().map(|&c| c as u8));
        b.extend_from_slice(&m.qreason);
        for x in &m.ms2_file {
            b.extend_from_slice(&x.to_le_bytes());
        }
        for x in &self.ident.neutral {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b.extend_from_slice(&self.ident.ion);
        b.extend_from_slice(&self.ident.src);
        for x in &self.iso.group {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b.extend(self.iso.charge.iter().map(|&c| c as u8));
        for x in &self.iso.family {
            b.extend_from_slice(&x.to_le_bytes());
        }
        for x in &self.snr {
            b.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.band.lo.iter().chain(&self.band.hi) {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b
    }
}

/// The reference m/z and the member m/z of every row of a table, in m/z order: the window of an ion is found by binary search.
struct MzIndex(Vec<(f64, u32)>);

impl MzIndex {
    fn new(t: &Aligned) -> MzIndex {
        let mut v: Vec<(f64, u32)> = Vec::with_capacity(t.len() + t.member_mz.len());
        for r in 0..t.len() {
            v.push((t.mz[r], r as u32));
            v.extend(t.members(r).map(|m| (t.member_mz[m], r as u32)));
        }
        v.retain(|e| !e.0.is_nan()); // a NaN m/z never matches
        v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        MzIndex(v)
    }

    /// Same answer as `Aligned::holds` on the table the index was built from.
    fn holds(&self, t: &Aligned, mz: f64, rt: f64, ppm: f64, rt_tol: f64) -> bool {
        let tol = half(mz, ppm);
        if !(mz.is_finite() && tol.is_finite()) {
            return t.holds(mz, rt, ppm, rt_tol);
        }
        self.window(mz, tol)
            .iter()
            .any(|&(x, r)| (x - mz).abs() <= tol && (t.rt[r as usize] - rt).abs() <= rt_tol)
    }

    /// The entries that can be within `tol` of `mz` (the window is widened a little; the exact test decides).
    fn window(&self, mz: f64, tol: f64) -> &[(f64, u32)] {
        let pad = (mz.abs() + tol) * 1e-12;
        let (lo, hi) = (mz - tol - pad, mz + tol + pad);
        let from = self.0.partition_point(|e| e.0 < lo);
        let to = from + self.0[from..].partition_point(|e| e.0 <= hi);
        &self.0[from..to]
    }
}
