//! The scans `flow_pfas` looks at (the MS2, and the M and M+2 of each feature in MS1), from an mzML or from the `.mzidx` index the page keeps (the browser never holds the mzML): the same fields either way, so the evidence of a
//! scan does not depend on where it was read.

use crate::flow_src::{Data, Extra};
use crate::pfas::chlorine;
use crate::sortc::SortC;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzml_estimate;

/// One MS2 scan: its position in the file, id, RT (min), selected ion, isolation window and centroids.
pub struct Ms2Scan {
    pub index: usize,
    pub id: String,
    pub rt: f64,
    pub prec: Option<f64>,
    pub iso: Option<(f64, f64)>,
    pub mz: Vec<f64>,
    pub y: Vec<f64>,
}

/// An isolation window wider than this (m/z) selects no single ion: a DIA window.
const DIA_WIDTH: f64 = 5.0;

impl Ms2Scan {
    /// True when the scan is the MS2 of the ion `mz`: the ion selected is within `tol` Da. A narrow window also lets in the neighbours of that ion, and the fragments of a strong
    /// PFAS would be evidence for each of them. A wide window, or one without a selected ion, counts for every ion it holds.
    pub fn is_of(&self, mz: f64, tol: f64) -> bool {
        match (self.iso, self.prec) {
            (Some((lo, hi)), p) if p.is_none() || hi - lo > DIA_WIDTH => mz >= lo && mz <= hi,
            (_, Some(p)) => (p - mz).abs() <= tol,
            _ => false,
        }
    }
}

/// The ion of a feature whose M and M+2 are read in MS1: m/z, RT (min), half width in Da.
pub struct Target {
    pub mz: f64,
    pub rt: f64,
    pub tol: f64,
}

/// What a file holds for the evidence: its MS2 scans, and for each target the (M, M+2) of the MS1 scans of its peak.
pub struct Scans {
    pub ms2: Vec<Ms2Scan>,
    pub ms1: Vec<Vec<(f64, f64)>>,
}

/// The intensity of a spectrum within `tol` of `mz`, summed as the index does.
fn window(s: &Spectrum, sorted: bool, mz: f64, tol: f64) -> f64 {
    let (lo, hi) = (mz - tol, mz + tol);
    let from = if sorted {
        s.mz.partition_point(|&x| x < lo)
    } else {
        0
    };
    (from..s.mz.len())
        .take_while(|&i| !sorted || s.mz[i] <= hi)
        .filter(|&i| s.mz[i] >= lo && s.mz[i] <= hi)
        .map(|i| s.intensity_f64(i))
        .sum()
}

/// (M, M+2) of every target in the MS1 scans of polarity `pol` (or of none) of a decoded run.
fn ms1_of_run(spectra: &[Spectrum], pol: i8, targets: &[Target]) -> Vec<Vec<(f64, f64)>> {
    let mut ms1: Vec<(&Spectrum, bool)> = spectra
        .iter()
        .filter(|s| s.level == 1 && (s.polarity == pol || s.polarity == 0))
        .map(|s| (s, s.mz.windows(2).all(|w| w[0] <= w[1])))
        .collect();
    ms1.sortc_by(|a, b| a.0.rt.total_cmp(&b.0.rt).then(a.0.index.cmp(&b.0.index)));
    targets
        .iter()
        .map(|t| {
            let from = ms1.partition_point(|s| s.0.rt < t.rt - chlorine::RT_HALF);
            ms1[from..]
                .iter()
                .take_while(|s| s.0.rt <= t.rt + chlorine::RT_HALF)
                .map(|&(s, sorted)| {
                    (
                        window(s, sorted, t.mz, t.tol),
                        window(s, sorted, t.mz + chlorine::STEP, t.tol),
                    )
                })
                .collect()
        })
        .collect()
}

/// `ms1_of_run` from the index: two m/z windows of the MS1 section for each target.
fn ms1_of_index<R: ReadAt>(
    ix: &mut Index<R>,
    pol: i8,
    targets: &[Target],
) -> Result<Vec<Vec<(f64, f64)>>> {
    let Some(si) = ix
        .section_of(1, Some(pol))
        .or_else(|| ix.section_of(1, Some(0)))
    else {
        return Ok(vec![Vec::new(); targets.len()]);
    };
    let rt = ix.arrays(si)?.rt.clone();
    let mut out = Vec::with_capacity(targets.len());
    for t in targets {
        let near: Vec<usize> = (0..rt.len())
            .filter(|&i| (rt[i] - t.rt).abs() <= chlorine::RT_HALF)
            .collect();
        if near.is_empty() {
            out.push(Vec::new());
            continue;
        }
        let mut sum = |mz: f64| -> Result<Vec<f64>> {
            let a = ix.search(si, mz - t.tol, false)?;
            let b = ix.search(si, mz + t.tol, true)?;
            ix.sum_window(si, a, b.max(a))
        };
        let (m, m2) = (sum(t.mz)?, sum(t.mz + chlorine::STEP)?);
        out.push(near.into_iter().map(|i| (m[i], m2[i])).collect());
    }
    Ok(out)
}

fn of_index(d: &mut Data, pol: i8, targets: &[Target]) -> Result<Scans> {
    let size = d.len() as u64;
    let mut ix = Index::open(d.at(), size)?;
    let ms1 = ms1_of_index(&mut ix, pol, targets)?;
    let mut out = Vec::new();
    for pol in [1i8, -1, 0] {
        let Some(si) = ix.section_of(2, Some(pol)) else {
            continue;
        };
        let ids = ix.arrays(si)?.scan_ids.clone();
        let mut peaks: Vec<(Vec<f64>, Vec<f64>)> = vec![Default::default(); ids.len()];
        ix.each_peak(si, 0, ix.sections[si].n_peaks, |p, mz, it| {
            if let Some(e) = peaks.get_mut(p) {
                e.0.push(mz);
                e.1.push(it);
            }
        })?;
        for (g, (mz, y)) in ids.iter().zip(peaks) {
            let Some(s) = (*g >= 0).then(|| ix.scans.get(*g as usize)).flatten() else {
                continue;
            };
            let prec = s.precursor.filter(|p| *p != 0.0);
            out.push(Ms2Scan {
                index: *g as usize,
                id: format!("scan={}", *g + 1),
                rt: s.rt,
                prec,
                iso: s.iso,
                mz,
                y,
            });
        }
    }
    out.sortc_by(|a, b| a.index.cmp(&b.index));
    Ok(Scans { ms2: out, ms1 })
}

/// The MS2 scans of a file in scan order and the MS1 of the targets; a file whose decoding does not fit in `cap` bytes (`held` bytes of files are in memory, at least its own) is refused
/// with `error.memoryBudget` (phase `read`).
pub fn scans_of(
    d: &mut Data,
    held: usize,
    cap: usize,
    pol: i8,
    targets: &[Target],
) -> Result<Scans> {
    if d.starts_with(b"MZIDX")? {
        mzml_estimate::check(held.max(d.len()) * 3, cap)?;
        return of_index(d, pol, targets);
    }
    let x = d.inputs()?;
    mzml_estimate::check(mzml_estimate::bytes(&x, held.max(d.len())), cap)?;
    let run = d.run()?;
    let extra = d.extras()?;
    let extra = if extra.len() == run.spectra.len() {
        extra
    } else {
        vec![Extra::default(); run.spectra.len()]
    };
    let ms1 = ms1_of_run(&run.spectra, pol, targets);
    let ms2 = run
        .spectra
        .into_iter()
        .zip(extra)
        .filter(|(s, _)| s.level == 2)
        .map(|(s, e)| {
            let y = (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect();
            let prec = s.precursor.filter(|p| *p != 0.0);
            Ms2Scan {
                index: s.index,
                id: s.id,
                rt: s.rt,
                prec,
                iso: e.iso,
                mz: s.mz,
                y,
            }
        })
        .collect();
    Ok(Scans { ms2, ms1 })
}

#[cfg(test)]
mod tests {
    use super::Ms2Scan;

    /// Invented ions: the one selected at 412.97 and a neighbour 0.09 above it, both inside the window.
    #[test]
    fn a_neighbour_in_a_narrow_window_is_not_the_ion_of_the_scan() {
        let of = |half: Option<f64>, prec: Option<f64>| {
            let s = Ms2Scan {
                index: 0,
                id: String::new(),
                rt: 5.0,
                prec,
                iso: half.map(|h| (412.97 - h, 412.97 + h)),
                mz: vec![],
                y: vec![],
            };
            [412.97, 413.06, 450.0].map(|mz| s.is_of(mz, 0.02))
        };
        assert_eq!(of(Some(0.75), Some(412.97)), [true, false, false]);
        assert_eq!(of(None, Some(412.97)), [true, false, false]);
        assert_eq!(of(Some(0.75), None), [true, true, false]);
        assert_eq!(of(Some(12.5), Some(412.97)), [true, true, false]);
        assert_eq!(of(None, None), [false; 3]);
    }
}
