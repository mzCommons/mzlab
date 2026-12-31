//! Files outside the kinetics (`qc` and `pool` roles, and the infusions): they are columns of the table but never part of the series. The pass skips them
//! for the MS2 of the rows; here it reads them once more and gives each row what they say, as indications and no score: whether the row has a peak
//! there, the MS2 scans in its window, and their spectrum compared with the parent. A run with no such file writes no key, so its bytes do not change.

use mzlab_core::idxread::{Index, ReadAt};

use super::build::{compare, delta_mass, limits, Res, RowInterp};
use super::comparison::VsParent;
use super::ms2link::{self, Ms2Scan};
use super::tree::LibNode;
use super::Inputs;
use crate::finder_base::ms2::{Consensus, Ms2Sorted};
use crate::prof::time;
use crate::table::no_peak;

/// The positions of the files the series pass leaves out: the infusions (read for the MSn tree) and the `qc`/`pool` files (read here).
#[derive(Debug, Clone, Copy, Default)]
pub struct Apart<'a> {
    pub infusion: &'a [usize],
    pub qc: &'a [usize],
}

impl Apart<'_> {
    /// True for a file that is no part of the series.
    pub fn has(&self, k: usize) -> bool {
        self.infusion.contains(&k) || self.qc.contains(&k)
    }
}

/// What one `qc` or `pool` file says of a row.
#[derive(Debug, Clone, PartialEq)]
pub struct QcFile {
    pub file: usize,
    /// The table has a peak of the row in this file.
    pub peak: bool,
    /// MS2 scans of the row inside its window in this file.
    pub scans: usize,
}

/// What the `qc` and `pool` files say of a row: never counted as treated, blank or replicate, and never in the kinetics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QcEvidence {
    pub files: Vec<QcFile>,
    /// The spectrum of all their clean scans and its comparison with the parent (None without scans or without a reference).
    pub consensus: Consensus,
    pub vs_parent: Option<VsParent>,
}

/// Reads each `qc` file once and gives every row its evidence; a row with no file in the list gets none.
pub fn attach<R: ReadAt>(
    inp: &Inputs,
    open: &mut dyn FnMut(usize) -> Res<Index<R>>,
    qc: &[usize],
    rows: &mut [RowInterp],
    ref_ms2: (&Consensus, &[LibNode], &[LibNode]),
) -> Res<()> {
    let t = inp.table;
    let mut per_row: Vec<Vec<(QcFile, Vec<Ms2Scan>)>> = rows.iter().map(|_| vec![]).collect();
    for &k in qc.iter().filter(|&&k| k < t.n_files) {
        let mut ix = time("open", || open(k))?;
        let m2 = Ms2Sorted::of(&mut ix);
        let mut all: Vec<(usize, Ms2Scan)> = vec![];
        for (i, r) in rows.iter().enumerate() {
            let lim = window(inp, r.row, k);
            let scans = ms2link::pick_scans_in(&ix, &m2, k, t.mz[r.row], lim, inp.link);
            all.extend(scans.into_iter().map(|s| (i, s)));
        }
        let mut scans: Vec<Ms2Scan> = all.iter().map(|x| x.1.clone()).collect();
        ms2link::fill_purity_with(&mut ix, inp.polarity, &mut scans, inp.link)
            .map_err(|e| e.to_string())?;
        ms2link::fill_peaks(&mut ix, &mut scans).map_err(|e| e.to_string())?;
        for (i, r) in rows.iter().enumerate() {
            let own: Vec<Ms2Scan> = all
                .iter()
                .zip(&scans)
                .filter(|((j, _), _)| *j == i)
                .map(|(_, s)| s.clone())
                .collect();
            let peak = !no_peak(t.state[t.cell(r.row, k)]);
            let file = QcFile {
                file: k,
                peak,
                scans: own.len(),
            };
            per_row[i].push((file, own));
        }
    }
    let (dda, nodes, entries) = ref_ms2;
    for (r, got) in rows.iter_mut().zip(per_row) {
        if got.is_empty() {
            continue;
        }
        let files = got.iter().map(|g| g.0.clone()).collect();
        let scans: Vec<Ms2Scan> = got.into_iter().flat_map(|g| g.1).collect();
        let pooled = ms2link::pool_with(&scans, inp.link);
        let own = r.change.first().filter(|_| r.on.is_none());
        let mz = t.mz[r.row];
        let delta = delta_mass(&inp.parent.neutral, own, mz, inp.parent.mz);
        let (vs_parent, _) = compare(inp, dda, nodes, entries, &scans, &pooled, mz, delta);
        r.qc = Some(QcEvidence {
            files,
            consensus: pooled.consensus,
            vs_parent,
        });
    }
    Ok(())
}

/// The window of the row in file `k`: its peak there, else the window of the row around its own time.
fn window(inp: &Inputs, row: usize, k: usize) -> (f64, f64) {
    let t = inp.table;
    let w = limits(t, row, k);
    if w.0.is_finite() {
        return w;
    }
    // no peak in this file: the edges of the row around its own time, so a scan the file triggered there still counts
    let ok = |x: f64| if x.is_finite() && x > 0.0 { x } else { 0.05 };
    if t.meta.is_empty() {
        return (t.rt[row] - 0.05, t.rt[row] + 0.05);
    }
    let q = t.meta.get(row);
    let at = t.rt[row];
    (
        at - ok(at - f64::from(q.rt_lo)),
        at + ok(f64::from(q.rt_hi) - at),
    )
}
