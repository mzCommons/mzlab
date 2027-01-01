//! Row reordering and filtering of `Aligned` column by column, in place: the extra memory is one small column, never a second table.
//! `permute` follows the cycles of the order; `compact` moves kept rows forward; the ragged member columns use one scratch column.

use crate::aligned::Aligned;

/// Rewrites `v` (rows of `stride` values) so that new row `i` is old row `order[i]`; `order` is a permutation. `seen` is scratch (cleared here).
fn permute<T: Copy>(v: &mut [T], order: &[u32], stride: usize, seen: &mut [bool]) {
    if v.is_empty() || stride == 0 {
        return;
    }
    seen.iter_mut().for_each(|s| *s = false);
    let mut tmp: Vec<T> = Vec::with_capacity(stride);
    for start in 0..order.len() {
        if seen[start] || order[start] as usize == start {
            continue;
        }
        tmp.clear();
        tmp.extend_from_slice(&v[start * stride..(start + 1) * stride]);
        let mut j = start;
        loop {
            seen[j] = true;
            let k = order[j] as usize;
            if k == start {
                v[j * stride..(j + 1) * stride].copy_from_slice(&tmp);
                break;
            }
            v.copy_within(k * stride..(k + 1) * stride, j * stride);
            j = k;
        }
    }
}

/// Keeps rows `keep[0] < keep[1] < ...` of `v` (rows of `stride` values), in place.
fn compact<T: Copy>(v: &mut Vec<T>, keep: &[u32], stride: usize) {
    if v.is_empty() {
        return;
    }
    for (i, &r) in keep.iter().enumerate() {
        let r = r as usize;
        if r != i {
            v.copy_within(r * stride..(r + 1) * stride, i * stride);
        }
    }
    v.truncate(keep.len() * stride);
    v.shrink_to_fit();
}

/// The member columns follow the rows of `order`: one scratch column at a time.
fn regroup(t: &mut Aligned, order: &[u32]) {
    let old = std::mem::take(&mut t.member_start);
    let mut start = Vec::with_capacity(order.len() + 1);
    start.push(0u32);
    for &r in order {
        let r = r as usize;
        start.push(start[start.len() - 1] + old[r + 1] - old[r]);
    }
    let total = start[order.len()] as usize;
    fn gather<T: Copy>(v: &mut Vec<T>, old: &[u32], order: &[u32], total: usize) {
        let mut out = Vec::with_capacity(total);
        for &r in order {
            out.extend_from_slice(&v[old[r as usize] as usize..old[r as usize + 1] as usize]);
        }
        *v = out;
    }
    gather(&mut t.member_mz, &old, order, total);
    gather(&mut t.member_rt, &old, order, total);
    gather(&mut t.member_role, &old, order, total);
    t.member_start = start;
}

impl Aligned {
    /// Applies `order` (new row `i` = old row `order[i]`, a permutation of all rows) to every column and drops the marks that are computed after the last
    /// sort (`ident`, `iso`, `tp`), as the rebuilt table did.
    pub(crate) fn permute_rows(&mut self, order: &[u32]) {
        let (n, nf) = (order.len(), self.n_files);
        let mut seen = vec![false; n];
        permute(&mut self.mz, order, 1, &mut seen);
        permute(&mut self.rt, order, 1, &mut seen);
        permute(&mut self.q3, order, 1, &mut seen);
        permute(&mut self.transition_polarity, order, 1, &mut seen);
        permute(&mut self.area, order, nf, &mut seen);
        permute(&mut self.height, order, nf, &mut seen);
        permute(&mut self.apex_rt, order, nf, &mut seen);
        permute(&mut self.width, order, nf, &mut seen);
        permute(&mut self.left, order, nf, &mut seen);
        permute(&mut self.state, order, nf, &mut seen);
        permute(&mut self.snr, order, nf, &mut seen);
        permute(&mut self.band.lo, order, 1, &mut seen);
        permute(&mut self.band.hi, order, 1, &mut seen);
        let m = &mut self.meta;
        if !m.is_empty() {
            permute(&mut m.rt_lo, order, 1, &mut seen);
            permute(&mut m.rt_hi, order, 1, &mut seen);
            permute(&mut m.charge, order, 1, &mut seen);
            permute(&mut m.q_shape, order, 1, &mut seen);
            permute(&mut m.q_snr, order, 1, &mut seen);
            permute(&mut m.q_fwhm, order, 1, &mut seen);
            permute(&mut m.qreason, order, 1, &mut seen);
            permute(&mut m.iso_m1, order, 1, &mut seen);
            permute(&mut m.ms2_file, order, 1, &mut seen);
            permute(&mut m.ms2_purity, order, 1, &mut seen);
        }
        if !self.member_start.is_empty() {
            regroup(self, order);
        }
        self.reset_marks();
    }

    /// Keeps the rows `keep` (ascending) in every column, in place; same dropped marks as `permute_rows`.
    pub(crate) fn keep_rows(&mut self, keep: &[u32]) {
        let nf = self.n_files;
        compact(&mut self.mz, keep, 1);
        compact(&mut self.rt, keep, 1);
        compact(&mut self.q3, keep, 1);
        compact(&mut self.transition_polarity, keep, 1);
        compact(&mut self.area, keep, nf);
        compact(&mut self.height, keep, nf);
        compact(&mut self.apex_rt, keep, nf);
        compact(&mut self.width, keep, nf);
        compact(&mut self.left, keep, nf);
        compact(&mut self.state, keep, nf);
        compact(&mut self.snr, keep, nf);
        compact(&mut self.band.lo, keep, 1);
        compact(&mut self.band.hi, keep, 1);
        let m = &mut self.meta;
        if !m.is_empty() {
            compact(&mut m.rt_lo, keep, 1);
            compact(&mut m.rt_hi, keep, 1);
            compact(&mut m.charge, keep, 1);
            compact(&mut m.q_shape, keep, 1);
            compact(&mut m.q_snr, keep, 1);
            compact(&mut m.q_fwhm, keep, 1);
            compact(&mut m.qreason, keep, 1);
            compact(&mut m.iso_m1, keep, 1);
            compact(&mut m.ms2_file, keep, 1);
            compact(&mut m.ms2_purity, keep, 1);
        }
        if !self.member_start.is_empty() {
            regroup(self, keep);
        }
        self.reset_marks();
    }

    fn reset_marks(&mut self) {
        self.ident = Default::default();
        self.iso = Default::default();
        self.tp = Default::default();
    }
}
