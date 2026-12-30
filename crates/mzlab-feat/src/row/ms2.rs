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
use crate::sortc::SortC;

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
    /// How the scan was measured (#8985).
    acq: Acq,
}

/// What the file states of one MS2 scan, for the comparison with the parent MS2 (`ion_evidence`): each part is missing when it is not known.
#[derive(Default)]
struct Acq {
    scan: String,
    /// The activation (`hcd`, `cid`, ...).
    method: String,
    energy: Option<f64>,
    /// `nce` when the file says its energies are normalized, else `ev` (the unit of the mzML term for collision energy).
    unit: &'static str,
    range: Option<(f64, f64)>,
    /// The share of the isolation window that is the ion and its isotopes in the survey scans around the MS2.
    purity: Option<f64>,
    /// The weakest peak of the spectrum, per cent of the base peak: what the scan shows it can see. Only from 10 peaks up.
    floor: Option<f64>,
}

impl RowMs2 {
    pub(super) fn own(&self) -> bool {
        self.own
    }
    pub(super) fn file(&self) -> usize {
        self.file
    }
}

/// Fewest peaks that tell how weak a peak this scan keeps.
const FLOOR_PEAKS: usize = 10;

/// Without the `interp` feature the filter text and the survey scans are not read: nothing is told of the acquisition.
#[cfg(not(feature = "interp"))]
fn acquisition<R: ReadAt>(_: &mut Index<R>, _: u32, _: i8, _: &[f64]) -> Result<Acq> {
    Ok(Acq::default())
}

#[cfg(feature = "interp")]
fn acquisition<R: ReadAt>(ix: &mut Index<R>, g: u32, pol: i8, y: &[f64]) -> Result<Acq> {
    let s = &ix.scans[g as usize];
    let nce = ix.run.get("nce").and_then(|v| v.bool()).unwrap_or(false);
    let (filter_ce, filter_range) = crate::interp::ms2link::parse_filter(&s.filter);
    let energy = s.collision_energy.or(filter_ce).filter(|e| e.is_finite());
    let base = y.iter().copied().fold(0.0, f64::max);
    let weakest = y
        .iter()
        .copied()
        .filter(|v| *v > 0.0)
        .fold(f64::INFINITY, f64::min);
    let mut a = Acq {
        scan: s.native.clone(),
        method: s.act.clone().unwrap_or_default().to_ascii_lowercase(),
        energy,
        unit: if nce { "nce" } else { "ev" },
        range: filter_range,
        purity: None,
        floor: (y.len() >= FLOOR_PEAKS && base > 0.0 && weakest.is_finite())
            .then(|| weakest / base * 100.0),
    };
    let mut one = [crate::interp::ms2link::Ms2Scan {
        file: 0,
        scan: g as usize,
        rt: s.rt,
        precursor: s.isolated_ion().unwrap_or(0.0),
        iso: s.iso.unwrap_or((0.0, 0.0)),
        ce: energy,
        scan_range: filter_range,
        purity: f64::NAN,
        chimeric: false,
        mz: vec![],
        it: vec![],
    }];
    if s.iso.is_some() && one[0].precursor > 0.0 {
        crate::interp::ms2link::fill_purity(ix, pol, &mut one)?;
        a.purity = Some(one[0].purity).filter(|p| p.is_finite() && (0.0..=1.0).contains(p));
    }
    Ok(a)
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
    build(idx, k, g, pol, own)
}

/// Most other files whose MS2 of the ion are given beside the one of the row.
const MOST_OTHERS: usize = 8;

/// The MS2 of the row's own ion in the files other than `not`, one scan per file (the strongest), the most intense first: what a missing fragment is read over
/// when one scan is not enough (`ion_evidence`, #8985). Only scans of the ion of the row; none when the row's own spectrum is not.
pub(super) fn others<R: ReadAt>(
    idx: &mut [Index<R>],
    t: &Aligned,
    r: usize,
    pol: i8,
    not: usize,
) -> Result<Vec<RowMs2>> {
    let isomers = Isomers::of_row(t, r);
    let mut found: Vec<(f64, usize, u32)> = Vec::new();
    for k in (0..t.n_files).filter(|&k| k != not && measured(t, r, k).is_some_and(|a| a > 0.0)) {
        let ion = crate::ms2spec::ion_of(t, r, k, pol);
        let scans = Ms2Scans::of(&idx[k]).of_ion(&idx[k], &ion);
        let scans = isomers.own(&idx[k], r, k, scans);
        if let Some(g) = scans.best(&idx[k]).filter(|_| scans.own) {
            found.push((idx[k].scans[g as usize].tic, k, g));
        }
    }
    found.sortc_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (_, k, g) in found.into_iter().take(MOST_OTHERS) {
        out.extend(build(idx, k, g, pol, true)?);
    }
    Ok(out)
}

/// The spectrum of scan `g` of file `k` with what the file states of it.
fn build<R: ReadAt>(
    idx: &mut [Index<R>],
    k: usize,
    g: u32,
    pol: i8,
    own: bool,
) -> Result<Option<RowMs2>> {
    let scan = &idx[k].scans[g as usize];
    let (prec, charge) = (scan.isolated_ion().unwrap_or(0.0), scan.charge);
    let window = scan.iso.filter(|w| {
        w.1 - w.0 <= crate::flow_ms2::WIDEST && isotope_reach(prec, charge, *w).is_some()
    });
    let Some((mz, y)) = read_peaks(&mut idx[k], pol, &[g])?.remove(&g) else {
        return Ok(None);
    };
    let acq = acquisition(&mut idx[k], g, pol, &y)?;
    Ok(Some(RowMs2 {
        file: k,
        prec,
        charge,
        own,
        window,
        mz,
        y,
        acq,
    }))
}

/// `,"acq":{...}` with what is known (nothing: no key).
fn write_acq(o: &mut Out, a: &Acq) {
    let mut first = true;
    let mut key = |o: &mut Out, k: &str| {
        o.raw(if first { ",\"acq\":{" } else { "," })
            .raw("\"")
            .raw(k)
            .raw("\":");
        first = false;
    };
    if !a.scan.is_empty() {
        key(o, "scan");
        o.str(&a.scan);
    }
    if !a.method.is_empty() {
        key(o, "method");
        o.str(&a.method);
    }
    if let Some(e) = a.energy {
        key(o, "energy");
        o.num(e);
        key(o, "energy_unit");
        o.str(a.unit);
    }
    if let Some((lo, hi)) = a.range {
        key(o, "mz_low");
        o.num(lo);
        key(o, "mz_high");
        o.num(hi);
    }
    if let Some(p) = a.purity {
        key(o, "purity");
        o.num(p);
    }
    if let Some(f) = a.floor {
        key(o, "min_rel");
        o.num(f);
    }
    if !first {
        o.raw("}");
    }
}

/// `{"file","prec","own"[,"window","charge"][,"acq"],"mz","y"[,"replicates"]}`, or `null`; `replicates` are the same of other files, from `others`.
pub(super) fn write(o: &mut Out, ms2: Option<RowMs2>, others: &[RowMs2], s: &[Sample]) {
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
    write_acq(o, &m.acq);
    o.raw(",\"mz\":");
    list(o, &m.mz);
    o.raw(",\"y\":");
    list(o, &m.y);
    if !others.is_empty() {
        o.raw(",\"replicates\":[");
        for (i, x) in others.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"file\":")
                .str(&s[x.file].file)
                .raw(",\"prec\":")
                .num(x.prec);
            write_acq(o, &x.acq);
            o.raw(",\"mz\":");
            list(o, &x.mz);
            o.raw(",\"y\":");
            list(o, &x.y);
            o.raw("}");
        }
        o.raw("]");
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn said(a: &Acq) -> String {
        let mut o = Out::default();
        write_acq(&mut o, a);
        o.0
    }

    #[test]
    fn what_is_not_known_is_not_written() {
        assert_eq!(said(&Acq::default()), "");
        let a = Acq {
            scan: "scan=7".into(),
            method: "hcd".into(),
            energy: Some(30.0),
            unit: "nce",
            range: Some((50.0, 400.0)),
            purity: Some(0.9),
            floor: None,
        };
        let t = said(&a);
        assert!(t.starts_with(",\"acq\":{\"scan\":\"scan=7\",\"method\":\"hcd\",\"energy\":30,\"energy_unit\":\"nce\""), "{t}");
        assert!(
            t.contains("\"mz_low\":50,\"mz_high\":400,\"purity\":0.9}"),
            "{t}"
        );
        // an energy comes with its unit, never without
        let b = Acq {
            energy: Some(10.0),
            unit: "ev",
            ..Acq::default()
        };
        assert_eq!(said(&b), ",\"acq\":{\"energy\":10,\"energy_unit\":\"ev\"}");
    }
}
