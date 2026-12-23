//! The feature table with its m/z corrected. Only the `mz` column (and the ions of a family, `member_mz`) is rewritten, in a copy of the file: same length, same meta, same ids (the
//! rows keep their place, so an id is still the position of its row). The m/z of a row is recomputed the way the alignment writes it (`align::AreaMean`: the mean of the m/z of the
//! files that detected it, weighted by their areas), each file's m/z first corrected with its model at the RT of its peak.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;

use crate::align::AreaMean;
use crate::aligned::CELL_DETECTED;
use crate::export::stem;
use crate::store::{f64_column_span, origin_from_meta, read_table_from};

/// The name of a file without its folder and its extension.
fn sample(name: &str) -> &str {
    stem(name.rsplit(['/', '\\']).next().unwrap_or(name))
}

use super::analyse::FileResult;

/// The corrected m/z of a measured one under an error in ppm.
fn corrected(mz: f64, err_ppm: f64) -> f64 {
    mz / (1.0 + err_ppm * 1e-6)
}

/// The position of the result for each column of the table, never one of the other polarity (`pol`, the one the table was detected in; a file that switches
/// polarity has a result for each). The SHA-256 of the file decides, else its name: a table made from a converted copy keeps the name (as `samples::rows_of`).
/// The place in the list counts only when one of the two does not say its SHA-256: two files that differ in both are two files.
fn by_column(
    inputs: &[(String, String)],
    results: &[FileResult],
    pol: Option<i8>,
) -> Vec<Option<usize>> {
    let right = |r: &FileResult| pol.is_none_or(|p| r.pol == p || r.pol == 0);
    let column = |(k, (name, sha)): (usize, &(String, String))| {
        let of_other = |r: &FileResult| {
            !r.sha256.is_empty() && (0..).zip(inputs).any(|(j, c)| j != k && c.1 == r.sha256)
        };
        let named = |r: &FileResult| sample(&r.name) == sample(name) && !of_other(r);
        let placed = || {
            let r = results.get(k).filter(|_| inputs.len() == results.len())?;
            ((sha.is_empty() || r.sha256.is_empty()) && right(r)).then_some(k)
        };
        results
            .iter()
            .position(|r| !sha.is_empty() && r.sha256 == *sha && right(r))
            .or_else(|| results.iter().position(|r| named(r) && right(r)))
            .or_else(placed)
            .filter(|&i| results[i].fitted)
    };
    inputs.iter().enumerate().map(column).collect()
}

fn put(out: &mut [u8], span: std::ops::Range<usize>, values: &[f64]) {
    for (c, v) in out[span].chunks_exact_mut(8).zip(values) {
        c.copy_from_slice(&v.to_le_bytes());
    }
}

/// The table with its m/z corrected, and the results that corrected a column of it.
pub(super) fn correct<T: ReadAt>(
    table: &mut T,
    size: u64,
    results: &[FileResult],
) -> Result<(Vec<u8>, Vec<bool>)> {
    let (t, meta) = read_table_from(table, size)?;
    if !t.q3.is_empty() {
        return Err(Error::new("err.flow.massacc.mrm"));
    }
    let inputs = origin_from_meta(&meta).inputs;
    if inputs.len() != t.n_files {
        return Err(Error::new("error.badMzfeat"));
    }
    let pol = crate::recipe::polarity_text(meta.get("recipe").and_then(|x| x.str()).unwrap_or(""));
    let cols = by_column(&inputs, results, pol);
    let mut mz = t.mz.clone();
    for (row, m) in mz.iter_mut().enumerate() {
        let (mut mean, mut any) = (AreaMean::default(), false);
        for (k, col) in cols.iter().enumerate() {
            let fr = col.map(|i| &results[i]);
            let c = t.cell(row, k);
            if t.state[c] != CELL_DETECTED || t.area[c].is_nan() || t.area[c] <= 0.0 {
                continue;
            }
            any |= fr.is_some();
            let here = fr.map_or(t.mz[row], |r| {
                corrected(t.mz[row], r.error_at(t.mz[row], f64::from(t.apex_rt[c])))
            });
            mean.add(here, t.area[c]);
        }
        if any && !mean.is_empty() {
            *m = mean.mean();
        }
    }
    let mut members = t.member_mz.clone();
    for (row, (new, old)) in mz.iter().zip(&t.mz).enumerate() {
        let factor = new / old;
        for j in t.members(row) {
            members[j] *= factor;
        }
    }
    let mut out = vec![0u8; size as usize];
    table.read_at(0, &mut out)?;
    let (mz_span, member_span) = (
        f64_column_span(&out, "mz")?,
        f64_column_span(&out, "member_mz")?,
    );
    put(&mut out, mz_span, &mz);
    put(&mut out, member_span, &members);
    let used = (0..results.len())
        .map(|i| cols.contains(&Some(i)))
        .collect();
    Ok((out, used))
}
