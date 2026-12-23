//! One survey per FAIMS cycle. A run that switches the compensation voltage takes one survey scan per voltage in turn, and an ion passes at some of them only:
//! read scan by scan its trace is a saw. The features read the scans of one cycle as one survey (`survey_of`), at the mean of their times, with the
//! intensities added. What belongs to a single scan (the purity of an MS2) reads `own_of`, where each scan has its place.

use std::sync::Arc;

use crate::idxread::{Index, ReadAt, Scan, ScanArrays, Section};
use crate::idxsample::OUT;
use crate::idxscan::faims_cv;
use crate::mzml::Run;
use crate::scanturn::{turns, Turn};

/// Peaks of two scans of a cycle this close are the same ion.
const SAME_PPM: f64 = 5.0;

impl Scan {
    /// The FAIMS compensation voltage of the scan, as its filter writes it.
    pub fn voltage(&self) -> Option<&str> {
        faims_cv(&self.filter)
    }
}

/// The filter without its voltage: the surveys of a cycle differ in the voltage alone.
fn but_voltage<'a>(filter: &'a str, v: &str) -> Option<(&'a str, &'a str)> {
    let (a, b) = filter.split_once("cv=")?;
    Some((a, b.strip_prefix(v)?))
}

/// The cycle of each scan (filter and polarity), from 0, and how many there are: a cycle ends at a voltage it already has, at a scan with none or at one of
/// another kind.
fn cycles(scans: &[(&str, i8)]) -> (Vec<u32>, usize) {
    let (mut of, mut n, mut from) = (Vec::with_capacity(scans.len()), 0usize, 0usize);
    for (k, &(f, pol)) in scans.iter().enumerate() {
        let v = faims_cv(f);
        let joins = k > from
            && v.is_some_and(|v| {
                scans[from..k].iter().all(|&(of, op)| {
                    let kind = |o| o != v && but_voltage(of, o) == but_voltage(f, v);
                    op == pol && faims_cv(of).is_some_and(kind)
                })
            });
        if !joins {
            from = k;
            n += 1;
        }
        of.push(n as u32 - 1);
    }
    (of, n)
}

/// The survey scans of `run` with those of each cycle as one, as `survey_of` gives them: the first scan at the mean time, with the peaks of all.
pub fn join_run(run: &mut Run) {
    let mut ms1: Vec<usize> = (0..run.spectra.len())
        .filter(|&k| run.spectra[k].level == 1)
        .collect();
    let sim: Vec<bool> = (ms1.iter())
        .map(|&k| crate::ionscale::has_sim(&run.spectra[k].filter))
        .collect();
    if let Some(t) = turns(&sim) {
        for (&k, _) in ms1.iter().zip(&t).filter(|(_, t)| **t == Turn::Sim) {
            let s = &mut run.spectra[k];
            (s.level, s.mz, s.intensity) = (0, Vec::new(), Vec::new());
        }
        ms1.retain(|&k| run.spectra[k].level == 1);
    }
    let kinds: Vec<(&str, i8)> = (ms1.iter())
        .map(|&k| (run.spectra[k].filter.as_str(), run.spectra[k].polarity))
        .collect();
    let (of, n) = cycles(&kinds);
    if n == ms1.len() {
        return;
    }
    let mut at = 0;
    for g in of.chunk_by(|a, b| a == b) {
        let group = &ms1[at..at + g.len()];
        at += g.len();
        if group.len() < 2 {
            continue;
        }
        let of_all = group.iter().map(|&k| &run.spectra[k]);
        let rt = of_all.clone().map(|s| s.rt).sum::<f64>() / group.len() as f64;
        let mut peaks: Vec<(f64, f64)> = of_all
            .flat_map(|s| s.mz.iter().zip(&s.intensity))
            .map(|(m, y)| (*m, f64::from(*y)))
            .collect();
        crate::sortc::by(&mut peaks, |a, b| a.0.total_cmp(&b.0));
        let (mut mz, mut it): (Vec<f64>, Vec<f64>) = peaks.into_iter().unzip();
        merge_close(&mut mz, &mut it);
        for &k in &group[1..] {
            // no peaks: the level takes it out of the surveys
            let s = &mut run.spectra[k];
            (s.level, s.mz, s.intensity) = (0, Vec::new(), Vec::new());
        }
        let first = &mut run.spectra[group[0]];
        first.rt = rt;
        first.mz = mz;
        first.intensity = it.iter().map(|&y| y as f32).collect();
        first.wide = None;
    }
}

impl Section {
    /// Whether a scan of this view is a cycle of FAIMS voltages: it can hold an ion twice (`merge_close`).
    pub fn joins(&self) -> bool {
        self.joined
    }
}

impl<R: ReadAt> Index<R> {
    /// The survey scans the features read: `own_of(1, pol)` with the scans of each FAIMS cycle as one and, in a run that takes full and SIM scans in turn
    /// (`scanturn`), without the SIM scans: a trace through both is zero at every second point.
    pub fn survey_of(&mut self, pol: Option<i8>) -> Option<usize> {
        let own = self.own_of(1, pol)?;
        if let Some(c) = self.cycles.iter().find(|c| c.0 == own) {
            return Some(c.1);
        }
        let full = self.full_scans(own, pol).unwrap_or(own);
        let to = self.joined(full, pol).unwrap_or(full);
        self.cycles.push((own, to));
        Some(to)
    }

    /// The section `own` without the SIM scans that take turns with its full scans; `None` in any other run.
    fn full_scans(&mut self, own: usize, pol: Option<i8>) -> Option<usize> {
        let whole = self.sections.get(own)?;
        let sim: Vec<bool> = (self.survey_scans(pol).enumerate())
            .filter(|(k, _)| {
                whole
                    .view
                    .as_deref()
                    .is_none_or(|v| v.get(*k) != Some(&OUT))
            })
            .map(|(_, s)| crate::ionscale::has_sim(&s.filter))
            .collect();
        if sim.len() != whole.n_scans {
            return None;
        }
        let keep: Vec<bool> = turns(&sim)?.iter().map(|t| *t != Turn::Sim).collect();
        Some(self.part_of(own, &keep))
    }

    fn joined(&mut self, own: usize, pol: Option<i8>) -> Option<usize> {
        let whole = self.sections.get(own)?;
        let all: Vec<&Scan> = self.survey_scans(pol).collect();
        let place = |k: usize| whole.view.as_deref().map_or(k as u32, |v| v[k]);
        if all.len() != whole.stored() {
            return None;
        }
        let kept: Vec<(&str, i8)> = (all.iter().enumerate())
            .filter(|(k, _)| place(*k) != OUT)
            .map(|(_, s)| (s.filter.as_str(), s.polarity))
            .collect();
        let (of, n) = cycles(&kept);
        if n == kept.len() {
            return None;
        }
        let view = (0..all.len())
            .map(|k| of.get(place(k) as usize).copied().unwrap_or(OUT))
            .collect();
        Some(self.push_view(own, n, view, true))
    }

    /// For each scan of `own_of(1, pol)` its place in `survey_of(pol)`, for a scan left out there that of the one before it; `None` when they are the same.
    pub fn survey_places(&mut self, pol: Option<i8>) -> Option<Vec<u32>> {
        let (own, to) = (self.own_of(1, pol)?, self.survey_of(pol)?);
        if own == to {
            return None;
        }
        let view: Arc<Vec<u32>> = self.sections[to].view.clone()?;
        let mine = self.sections[own].view.clone();
        let mut last = 0;
        let places = (view.iter().enumerate())
            .filter(|(k, _)| mine.as_deref().is_none_or(|v| v[*k] != OUT))
            .map(|(_, &at)| {
                if at != OUT {
                    last = at;
                }
                last
            });
        Some(places.collect())
    }
}

impl ScanArrays {
    /// The arrays of the file with the scans of each cycle as one: the mean time, the first scan, the signal of all and the highest base peak.
    pub(crate) fn by_cycle(self, view: &[u32], n: usize) -> ScanArrays {
        let mut out = ScanArrays {
            rt: vec![0.0; n],
            scan_ids: vec![-1; n],
            sumint: vec![0.0; n],
            bp_mz: vec![0.0; n],
            bp_inten: vec![f64::NEG_INFINITY; n],
        };
        let mut size = vec![0u32; n];
        for (k, &g) in view.iter().enumerate().filter(|x| *x.1 != OUT) {
            let g = g as usize;
            size[g] += 1;
            out.rt[g] += self.rt[k];
            out.sumint[g] += self.sumint[k];
            if size[g] == 1 {
                out.scan_ids[g] = self.scan_ids[k];
            }
            if size[g] == 1 || self.bp_inten[k] > out.bp_inten[g] {
                (out.bp_mz[g], out.bp_inten[g]) = (self.bp_mz[k], self.bp_inten[k]);
            }
        }
        for (t, &m) in out.rt.iter_mut().zip(&size) {
            *t /= f64::from(m.max(1));
        }
        out
    }
}

/// One peak for each ion of a spectrum that joins the scans of a cycle: neighbours within `SAME_PPM` become their sum at the mean m/z weighted by intensity.
/// `mz` ascending.
pub fn merge_close(mz: &mut Vec<f64>, it: &mut Vec<f64>) {
    let mut n = 0;
    for k in 0..mz.len().min(it.len()) {
        let (m, y) = (mz[k], it[k]);
        if n > 0 && m - mz[n - 1] <= m * SAME_PPM * 1e-6 {
            let sum = it[n - 1] + y;
            if sum > 0.0 {
                mz[n - 1] = (mz[n - 1] * it[n - 1] + m * y) / sum;
            }
            it[n - 1] = sum;
        } else {
            (mz[n], it[n]) = (m, y);
            n += 1;
        }
    }
    mz.truncate(n);
    it.truncate(n);
}

#[cfg(test)]
#[path = "idxcycle_tests.rs"]
mod tests;
