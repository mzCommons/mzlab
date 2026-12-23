//! The first peaks that go to the scratch file, when the budget of pass 1 runs out.
use super::{Group, NB};
use crate::error::Result;
use crate::mzidx_spill::{Parts, Spill};

/// The budget ran out with a scratch file: what is kept goes to it in the order of the scans (the groups merged by scan number), and the next scans follow it.
#[allow(clippy::indexing_slicing, clippy::cast_possible_truncation)] // the indexes come from the groups just counted; `f32` groups hold widened `f32` values
pub(super) fn start(groups: &mut [Group], sp: &mut dyn Spill) -> Result<Parts> {
    let mut counts = vec![0u64; NB];
    for g in groups.iter() {
        for (c, &x) in counts.iter_mut().zip(&g.counts) {
            *c += u64::from(x);
        }
    }
    let mut parts = Parts::new(&counts);
    let mut next = vec![0usize; groups.len()];
    loop {
        // the group whose next scan comes first (the first group on a tie); its peaks of that scan follow one another, so they go as a run
        let mut best: Option<(usize, u32)> = None;
        for (i, g) in groups.iter().enumerate() {
            if let Some(p) = g.peak(next[i])
                && best.is_none_or(|(_, b)| p.2 < b)
            {
                best = Some((i, p.2));
            }
        }
        let Some((i, pos)) = best else {
            break;
        };
        while let Some((mz, it, p)) = groups[i].peak(next[i]) {
            if p != pos {
                break;
            }
            next[i] += 1;
            if groups[i].f32 {
                // the kept values are `f32` widened: narrowing them back is exact
                parts.push32(sp, mz as f32, it as f32, pos)?;
            } else {
                parts.push(sp, mz, it, pos, groups[i].level == 1)?;
            }
        }
    }
    Ok(parts)
}
