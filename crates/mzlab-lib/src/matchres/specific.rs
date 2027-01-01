//! How specific each matched fragment is (`PeakPair::frag_df`): the share of the searched spectra that have a peak at that m/z, read from the fragment index
//! (no new index). A high entropy that rests on common ions is told apart from one that rests on rare ones. Nothing is ranked or hidden by it.

use super::{in_lib, Compound, MatchParams, PairKind};
use crate::clean::MZ_SCALE;
use crate::error::Result;
use crate::io::Source;
use crate::libset::LibSet;
use mzlab_picchi::sortc::SortC;

/// A fragment found in at most this share of the searched spectra counts as specific.
pub const RARE: f64 = 0.01;
/// Upper precursor bound of the ranges asked for (below the quantised `u32` limit of the index).
const MAX_PREC: f64 = 40_000.0;

/// Fills `frag_df` of the direct pairs and `specific` of every spectrum with a precursor; the shares are those of the libraries of the search mask that
/// hold spectra of the query's polarity.
pub(super) fn fill<S: Source>(
    set: &LibSet<S>,
    p: &MatchParams,
    pol: i8,
    compounds: &mut [Compound],
) -> Result<()> {
    let mut mzs: Vec<f64> = Vec::new();
    for c in compounds.iter() {
        for s in c.spectra.iter().filter(|s| s.library_prec > 0.0) {
            mzs.extend(
                s.pairs
                    .iter()
                    .filter(|x| x.kind == PairKind::Direct)
                    .map(|x| x.library_mz),
            );
        }
    }
    if mzs.is_empty() {
        return Ok(());
    }
    mzs.sortc_by(|a, b| a.total_cmp(b));
    mzs.dedup();
    let mut total = 0u64;
    let mut seen: Vec<Vec<bool>> = Vec::new();
    let mut ranges = Vec::new();
    for k in 0..set.len() {
        let on = p.mask & (1 << k) != 0;
        let lib = set.lib(k).filter(|_| on);
        let r = match lib {
            Some(l) => in_lib(k as u16, l.ranges(pol, 0.0, MAX_PREC))?,
            None => Vec::new(),
        };
        total += r.iter().map(|x| u64::from(x.end - x.start)).sum::<u64>();
        seen.push(Vec::new());
        ranges.push(r);
    }
    if total == 0 {
        return Ok(());
    }
    let mut df: Vec<f64> = Vec::with_capacity(mzs.len());
    for &mz in &mzs {
        let tol = (p.frag.at(mz) * MZ_SCALE).round();
        let (lo, hi) = (
            ((mz * MZ_SCALE) - tol).max(0.0) as u32,
            ((mz * MZ_SCALE) + tol) as u32,
        );
        let mut n = 0u64;
        for k in 0..set.len() {
            let Some(lib) = set.lib(k).filter(|_| !ranges[k].is_empty()) else {
                continue;
            };
            let mark = &mut seen[k];
            if mark.is_empty() {
                mark.resize(lib.n_spectra() as usize, false);
            }
            let mut touched: Vec<u32> = Vec::new();
            let read = lib.for_each_entry(false, lo, hi, |_, sp, _| {
                if !mark[sp as usize] && ranges[k].iter().any(|r| r.contains(&sp)) {
                    mark[sp as usize] = true;
                    touched.push(sp);
                }
            });
            in_lib(k as u16, read)?;
            n += touched.len() as u64;
            for sp in touched {
                mark[sp as usize] = false;
            }
        }
        df.push(n as f64 / total as f64);
    }
    for c in compounds.iter_mut() {
        for s in c.spectra.iter_mut().filter(|s| s.library_prec > 0.0) {
            let mut rare = 0;
            for x in s.pairs.iter_mut().filter(|x| x.kind == PairKind::Direct) {
                if let Ok(i) = mzs.binary_search_by(|v| v.total_cmp(&x.library_mz)) {
                    x.frag_df = Some(df[i]);
                    rare += usize::from(df[i] <= RARE);
                }
            }
            s.specific = Some(rare);
        }
    }
    Ok(())
}
