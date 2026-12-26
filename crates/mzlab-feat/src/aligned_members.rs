//! The ions that sit inside the family of another row, as rows of their own for the transformation products. The table of a series groups an ion, its
//! isotopologues, adducts and in-source fragments in one row, so a product that is the in-source fragment of another product, or co-elutes with it, has
//! no row (it is only a member). Here those ions are taken from the table of the same files "per ion" and appended, with the role they had in the family.

use crate::aligned::{Aligned, RowQ};
use crate::axis::half;
use crate::table::{ROLE_ISF, ROLE_M, ROLE_UNDETERMINED};

#[cfg(test)]
#[path = "aligned_members_tests.rs"]
mod aligned_members_tests;

/// The roles of a member that make a row of its own: not the isotopologues and the adducts, which are the same compound as the row that holds them.
pub fn becomes_row(role: u8) -> bool {
    matches!(role, ROLE_M | ROLE_ISF | ROLE_UNDETERMINED)
}

/// m/z and row, in m/z order: the window of an ion is found by binary search.
fn by_mz(mz: impl Iterator<Item = f64>) -> Vec<(f64, u32)> {
    let mut v: Vec<(f64, u32)> = mz
        .enumerate()
        .filter(|e| !e.1.is_nan())
        .map(|(i, m)| (m, i as u32))
        .collect();
    v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    v
}

fn window(v: &[(f64, u32)], mz: f64, ppm: f64) -> &[(f64, u32)] {
    let tol = half(mz, ppm);
    let from = v.partition_point(|e| e.0 < mz - tol);
    let to = from + v[from..].partition_point(|e| e.0 <= mz + tol);
    &v[from..to]
}

/// The m/z, the RT and the role of a row added by `append_family_ions`.
pub type AddedRow = (f64, f64, u8);

impl Aligned {
    /// Appends the ions of `ions` (a table of the same files "per ion") that are non-reference members of a row of `self` with a role of `becomes_row`, unless
    /// a row of `self` is that ion already (m/z within `ppm`, RT within `rt_tol` minutes). The new row holds its ion alone, with the role it had as a member.
    /// Returns the m/z, the RT and the role of each row added, in the order added. Nothing is added to a table of MRM transitions or of other files.
    pub fn append_family_ions(&mut self, ions: &Aligned, ppm: f64, rt_tol: f64) -> Vec<AddedRow> {
        if self.member_start.is_empty()
            || ions.n_files != self.n_files
            || !self.q3.is_empty()
            || !ions.q3.is_empty()
        {
            return Vec::new();
        }
        let refs = by_mz(self.mz.iter().copied());
        let all = by_mz(ions.mz.iter().copied());
        let mut chosen: Vec<(u32, u8)> = Vec::new();
        for r in 0..self.len() {
            for k in self.members(r).skip(1) {
                let role = self.member_role[k];
                if !becomes_row(role) {
                    continue;
                }
                let (mz, rt) = (self.member_mz[k], f64::from(self.member_rt[k]));
                let near = window(&all, mz, ppm)
                    .iter()
                    .filter(|e| (ions.rt[e.1 as usize] - rt).abs() <= rt_tol)
                    .min_by(|a, b| {
                        let d = |e: &&(f64, u32)| (ions.rt[e.1 as usize] - rt).abs();
                        d(a).total_cmp(&d(b))
                    });
                let Some(&(m, j)) = near else { continue };
                let held = window(&refs, m, ppm)
                    .iter()
                    .any(|e| (self.rt[e.1 as usize] - ions.rt[j as usize]).abs() <= rt_tol);
                if !held {
                    chosen.push((j, role));
                }
            }
        }
        chosen.sort_unstable_by_key(|c| c.0);
        chosen.dedup_by_key(|c| c.0);
        let mut added = Vec::with_capacity(chosen.len());
        for (j, role) in chosen {
            let j = j as usize;
            self.mz.push(ions.mz[j]);
            self.rt.push(ions.rt[j]);
            self.push_cells(ions, j);
            if !self.meta.is_empty() {
                self.meta.push(&if ions.meta.len() == ions.len() {
                    ions.meta.get(j)
                } else {
                    RowQ::NONE
                });
            }
            self.member_mz.push(ions.mz[j]);
            self.member_rt.push(ions.rt[j] as f32);
            self.member_role.push(role);
            self.member_start.push(self.member_mz.len() as u32);
            added.push((ions.mz[j], ions.rt[j], role));
        }
        added
    }
}
