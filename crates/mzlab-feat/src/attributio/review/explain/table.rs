//! The sub-formulas of an ion as a table sorted by mass: the walk of the grid of counts, kept to the masses the peaks can ask for.

use super::{atom_mass, rdbe_weight, too_many_subformulas, Formula, SubTable, ELECTRON};
use crate::sortc::SortC;

/// Merged windows of `ppm` around the m/z `exp` and around each of them moved by the `shifts`: all that `assign` can look at.
pub(super) fn windows(exp: &[f64], shifts: &[f64], ppm: f64) -> Vec<(f64, f64)> {
    let mut all: Vec<(f64, f64)> = std::iter::once(&0.0)
        .chain(shifts)
        .flat_map(|sh| exp.iter().map(move |m| m + sh))
        // a little wider than the tolerance, so that no rounding drops a row at the edge
        .map(|m| (m - m.abs() * ppm * 1.01e-6, m + m.abs() * ppm * 1.01e-6))
        .collect();
    all.sortc_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by(|next, kept| {
        let joined = next.0 <= kept.1;
        if joined {
            kept.1 = kept.1.max(next.1);
        }
        joined
    });
    all
}

/// The masses a row must have to be kept: the merged `windows`, with a bit per bucket of `BUCKET` Da that any of them touches, asked first.
pub(super) struct Near {
    windows: Vec<(f64, f64)>,
    bits: Vec<u64>,
    top: f64,
}

/// Width of a bucket of `Near`, Da.
const BUCKET: f64 = 1.0 / 64.0;

impl Near {
    pub(super) fn of(windows: Vec<(f64, f64)>) -> Near {
        let top = windows.last().map_or(0.0, |w| w.1);
        let mut bits = vec![0u64; (top.max(0.0) / BUCKET) as usize / 64 + 1];
        for w in &windows {
            for b in (w.0.max(0.0) / BUCKET) as usize..=(w.1.max(0.0) / BUCKET) as usize {
                bits[b / 64] |= 1 << (b % 64);
            }
        }
        Near { windows, bits, top }
    }

    fn holds(&self, m: f64) -> bool {
        let b = (m.max(0.0) / BUCKET) as usize;
        if self
            .bits
            .get(b / 64)
            .is_none_or(|w| w & (1 << (b % 64)) == 0)
        {
            return false;
        }
        let k = self.windows.partition_point(|w| w.0 <= m);
        k > 0 && m <= self.windows[k - 1].1
    }
}

/// `subformula_table` with only the rows whose mass `near` holds (every row without it): sorting the whole grid was most of the time of one candidate,
/// and then walking it, so the sums are carried from one cell to the next and a run above the last window is stepped over.
pub(super) fn table_where(
    ion: &Formula,
    pol: &str,
    adduct: &str,
    max_n: i64,
    near: Option<&Near>,
) -> Option<SubTable> {
    let els: Vec<String> = ion.keys().cloned().collect();
    let radix: Vec<i64> = els.iter().map(|e| ion[e] + 1).collect();
    if too_many_subformulas(ion, max_n) {
        return None;
    }
    let mass: Vec<f64> = els.iter().map(|e| atom_mass(e)).collect::<Option<_>>()?;
    let w: Vec<f64> = els.iter().map(|e| rdbe_weight(e)).collect();
    let cation = ["Na", "K"]
        .into_iter()
        .find(|c| adduct.contains(c) && (adduct == "[M+Na]+" || adduct == "[M+K]+"))
        .and_then(|c| els.iter().position(|e| e == c).map(|k| (k, ion[c])));
    let electron = if pol == "POS" { -ELECTRON } else { ELECTRON };
    // no sum of atoms above `top` can be kept: the atoms only add mass
    let top = near.map_or(f64::INFINITY, |n| n.top - electron + 1e-6);
    let last = els.len().checked_sub(1)?;
    let mut rows: Vec<(f64, u32)> = Vec::new();
    let mut counts = vec![0i64; els.len()];
    // (mass, rdbe, atoms) of the elements before k, added in the order of the elements
    let mut pre = vec![(0.0f64, 1.0f64, 0i64); els.len()];
    let mut stride = vec![1u64; els.len()];
    for k in (0..last).rev() {
        stride[k] = stride[k + 1] * radix[k + 1] as u64;
    }
    let mut from = 0;
    let mut cell = 0u64;
    loop {
        for k in from..last {
            let p = pre[k];
            let c = counts[k];
            pre[k + 1] = (p.0 + c as f64 * mass[k], p.1 + c as f64 * w[k], p.2 + c);
        }
        let p = pre[last];
        for n in 0..radix[last] {
            let tot = p.0 + n as f64 * mass[last];
            if tot > top {
                break;
            }
            let m = tot + electron;
            if near.is_some_and(|x| !x.holds(m)) {
                continue;
            }
            let rdbe = p.1 + n as f64 * w[last];
            let atoms = p.2 + n;
            counts[last] = n;
            if rdbe >= -0.5 && atoms > 0 && cation.is_none_or(|(k, c)| counts[k] == c) {
                rows.push((m, (cell + n as u64) as u32));
            }
        }
        // the next run; a digit whose start is already above `top` goes back to 0 and carries
        let mut d = last;
        loop {
            if d == 0 {
                rows.sortc_by(|a, b| a.0.total_cmp(&b.0));
                return Some(SubTable {
                    elements: els,
                    radix,
                    masses: rows.iter().map(|r| r.0).collect(),
                    cells: rows.iter().map(|r| r.1).collect(),
                });
            }
            d -= 1;
            cell += stride[d];
            counts[d] += 1;
            if counts[d] < radix[d] && pre[d].0 + counts[d] as f64 * mass[d] <= top {
                break;
            }
            cell -= counts[d] as u64 * stride[d];
            counts[d] = 0;
        }
        from = d;
    }
}
