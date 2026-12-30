//! The `ms2` of `row_traces/2`: the product spectrum of a row, the one the exports use.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::isolated_ion::isotope_reach;
use mzlab_core::json::Out;

use super::list;
use crate::aligned::Aligned;
use crate::ms2isomer::Isomers;
use crate::ms2own::Ms2Scans;
use crate::ms2spec::read_peaks;
use crate::norm::measured;
use crate::samples::Sample;

/// The MS2 of a row.
pub(super) struct RowMs2 {
    file: usize,
    /// The isolated ion and its charge.
    prec: f64,
    charge: Option<i64>,
    /// Whether it is the ion of the row.
    own: bool,
    /// The isolation window, when it holds an isotope peak of the ion.
    window: Option<(f64, f64)>,
    mz: Vec<f64>,
    y: Vec<f64>,
}

/// The MS2 the exports use for row `r` (`ms2spec`): of its ion in the file of its purest MS2, else in the other files where it has a peak. When no file isolated
/// its ion, the scan of the neighbour that was, told apart by `own` false.
pub(super) fn of<R: ReadAt>(
    idx: &mut [Index<R>],
    t: &Aligned,
    r: usize,
    pol: i8,
) -> Result<Option<RowMs2>> {
    let home = t.meta.ms2_file[r] as usize;
    let isomers = Isomers::of_row(t, r);
    let mut best: Option<(usize, u32, bool, f64)> = None;
    let others =
        (0..t.n_files).filter(|&k| k != home && measured(t, r, k).is_some_and(|a| a > 0.0));
    for k in std::iter::once(home).chain(others) {
        let ion = crate::ms2spec::ion_of(t, r, k, pol);
        let found = Ms2Scans::of(&idx[k]).of_ion(&idx[k], &ion);
        let found = isomers.own(&idx[k], r, k, found);
        let Some(g) = found.best(&idx[k]).filter(|_| found.own || k == home) else {
            continue;
        };
        let tic = idx[k].scans[g as usize].tic;
        if best.is_none_or(|b| found.own && (!b.2 || tic > b.3)) {
            best = Some((k, g, found.own, tic));
        }
        if k == home && found.own {
            break;
        }
    }
    let Some((k, g, own, _)) = best else {
        return Ok(None);
    };
    let scan = &idx[k].scans[g as usize];
    let (prec, charge) = (scan.isolated_ion().unwrap_or(0.0), scan.charge);
    let window = scan.iso.filter(|w| {
        w.1 - w.0 <= crate::flow_ms2::WIDEST && isotope_reach(prec, charge, *w).is_some()
    });
    Ok(read_peaks(&mut idx[k], pol, &[g])?
        .remove(&g)
        .map(|(mz, y)| RowMs2 {
            file: k,
            prec,
            charge,
            own,
            window,
            mz,
            y,
        }))
}

/// `{"file","prec","own"[,"window","charge"],"mz","y"}`, or `null`.
pub(super) fn write(o: &mut Out, ms2: Option<RowMs2>, s: &[Sample]) {
    let Some(m) = ms2 else {
        o.raw("null");
        return;
    };
    o.raw("{\"file\":")
        .str(&s[m.file].file)
        .raw(",\"prec\":")
        .num(m.prec);
    o.raw(",\"own\":").raw(if m.own { "true" } else { "false" });
    if let Some((lo, hi)) = m.window {
        o.raw(",\"window\":[").num(lo).raw(",").num(hi).raw("]");
        o.raw(",\"charge\":").int(m.charge.unwrap_or(0));
    }
    o.raw(",\"mz\":");
    list(o, &m.mz);
    o.raw(",\"y\":");
    list(o, &m.y);
    o.raw("}");
}

#[cfg(all(feature = "record", feature = "interp"))]
impl RowMs2 {
    /// Only singly charged, owned spectra can support the structural reading.
    pub(super) fn owned_peaks(self) -> Vec<(f64, f64)> {
        if !self.own || self.charge.is_some_and(|z| z.unsigned_abs() > 1) {
            return Vec::new();
        }
        self.mz.into_iter().zip(self.y).collect()
    }
}
