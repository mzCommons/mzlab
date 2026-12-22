//! `raw ms2 checks` = `/api/rawchecks` (`docs/agenti/raw-ms2.md`): two checks on the precursor of a spectrum, from the MS1 scan that came before its MS2 scans.
//! Purity: the share of the ion current in the isolation window that lies on the precursor (a chimeric scan has less than `PURITY_MIN`).
//! Isotope fit: how well the pattern of a given ion formula fits the MS1 peaks above the precursor (`isoscore::isotope_score`); high resolution only,
//! a unit-resolution file answers `low_resolution`. Nothing is rescored: both numbers are those of `tp.link` and of the isotope score of the ion fit.

use crate::composition::{adduct_atoms, Counts};
use crate::elements::parse_formula;
use crate::error::Result;
use crate::idxread::ReadAt;
use crate::isoscore::{isotope_score, IsoOpts};
use crate::json::{round, Out};
use crate::rawms2::{bad, Ask, Tol, TolUsed, HR_WORDS, LEVEL, TOL_DA};
use crate::rawscan::ScanOut;
use crate::routes::{Query, Routes};

/// Purity below which a scan is chimeric (the `PURITY_MIN` of `tp.link`), and the precursor window of the purity at high resolution (ppm).
pub const PURITY_MIN: f64 = 0.8;
pub const PURITY_PPM: f64 = 5.0;
/// The isolation window assumed (Da, each side) for a scan whose file does not give one.
pub const ASSUMED_HALF: f64 = 0.5;
/// MS1 peaks from this far below the precursor to this far above it (Da) are scored against the pattern of a formula.
const SPAN: (f64, f64) = (1.0, 10.0);
/// Most product-ion scans read (the nearest to the middle of `rt`).
const MAX_SCANS: usize = 50;

/// The ion formulas to score and their charge.
#[derive(Clone, Debug, PartialEq)]
pub struct Checks {
    pub formulas: Vec<String>,
    /// `None`: the sign of the polarity read.
    pub z: Option<i32>,
}

impl Checks {
    /// `formula=F1,F2` (ion formulas with their adduct atoms) and `z=N`.
    pub fn of(q: &Query) -> Result<Checks> {
        let formulas: Vec<String> = q
            .some("formula")
            .map(|v| v.split(',').map(|t| t.trim().to_string()).collect())
            .unwrap_or_default();
        let z = match q.some("z") {
            None => None,
            Some(v) => match v.trim().parse::<i32>() {
                Ok(z) if z != 0 && (-8..=8).contains(&z) => Some(z),
                _ => return Err(bad("z", v)),
            },
        };
        Ok(Checks { formulas, z })
    }
}

/// The tolerance of the question, else 5 ppm at high resolution, else 0.5 Da. A tolerance asked in ppm says the data are high resolution.
fn tolerance(ask: &Ask, analyzer: Option<String>) -> (TolUsed, bool) {
    let hr = matches!(ask.tol, Some(Tol::Ppm(_)))
        || analyzer.as_deref().is_some_and(|a| {
            let a = a.to_ascii_lowercase();
            HR_WORDS.iter().any(|w| a.contains(w))
        });
    let (tol, source) = match (ask.tol, hr) {
        (Some(t), _) => (t, "user"),
        (None, true) => (Tol::Ppm(PURITY_PPM), "analyzer"),
        (None, false) => (Tol::Da(TOL_DA), "unit"),
    };
    (
        TolUsed {
            tol,
            source,
            analyzer,
        },
        hr,
    )
}

/// The peaks (m/z, intensity) of one MS1 scan, by its position in the section.
type Ms1Peaks = (usize, Vec<(f64, f64)>);

/// One product-ion scan of the precursor: its time, window and the position of the MS1 scan read for it.
struct Pick {
    rt: f64,
    window: (f64, f64),
    assumed: bool,
    ms1: usize,
}

impl<R: ReadAt> Routes<R> {
    /// `/api/rawchecks?precursor=P[&rt=A,B][&formula=F1,F2][&z=N][&tol=DA|&ppm=P]`: the members, summary and rows of `raw-ms2/1` with `op=checks`.
    /// Not part of `raw_ms2_route`: the isotope code stays out of the `rawms2` module and goes in the module `rawchecks`, which loads at the first request.
    pub fn raw_checks_route(&mut self, q: &Query) -> Result<Option<String>> {
        let mut x = Query(q.0.clone());
        x.0.retain(|(k, _)| k != "op");
        x.0.push(("op".into(), "checks".into()));
        let o = self.ms2_checks(&Ask::of(&x)?)?;
        Ok(Some(format!(
            "{{{},\"summary\":{},\"rows\":[{}]}}",
            o.members,
            o.summary,
            o.rows.join(",")
        )))
    }

    /// The answer of `op=checks` for this sample.
    pub fn ms2_checks(&mut self, ask: &Ask) -> Result<ScanOut> {
        let prec = ask.precursor.unwrap_or(f64::NAN);
        let want = ask.checks.clone().unwrap_or(Checks {
            formulas: vec![],
            z: None,
        });
        // read here and not in `Checks::of`, so that `rawms2`, which parses the question, does not link the formula reader
        if let Some(f) = want.formulas.iter().find(|f| ion_of(f, 1).is_none()) {
            return Err(bad("formula", f));
        }
        let z = want.z.unwrap_or(i32::from(self.pol.unwrap_or(1)));
        let s1 = self.idx.section_of(1, self.pol);
        let analyzer = match s1 {
            Some(si) => {
                let (ar, scans) = self.idx.arrays_scans(si)?;
                ar.scan_ids
                    .iter()
                    .filter_map(|&k| scans.get(k as usize)?.an.clone())
                    .find(|a| !a.is_empty() && a != "?")
            }
            None => None,
        };
        let (tol, hr) = tolerance(ask, analyzer);
        let half = tol.tol.at(prec);
        let ms1_rt: Vec<f64> = match s1 {
            Some(si) => self.idx.arrays(si)?.rt.clone(),
            None => vec![],
        };
        // polarity of each MS1 scan: a mixed file must pair an MS2 with an MS1 of its own sign
        let ms1_pol: Vec<i8> = match s1 {
            Some(si) => {
                let (ar, scans) = self.idx.arrays_scans(si)?;
                ar.scan_ids
                    .iter()
                    .map(|&k| scans.get(k as usize).map_or(0, |s| s.polarity))
                    .collect()
            }
            None => vec![],
        };
        let (picks, n_ms2) = self.ms2_picks(ask, (prec, half), (&ms1_rt, &ms1_pol))?;
        let peaks = match s1 {
            Some(si) => self.ms1_peaks(si, &picks, prec, ms1_rt.len())?,
            None => Vec::new(),
        };
        let of = |pos: usize| peaks.iter().find(|p| p.0 == pos).map(|p| &p.1);
        let pur = purities(&picks, &peaks, prec, half, z.unsigned_abs().max(1));
        // the isotope fit on the MS1 scan of the first scan of the list
        let iso_pos = picks.first().map(|p| p.ms1);
        let obs: Vec<(f64, f64)> = iso_pos
            .and_then(of)
            .map(|v| {
                v.iter()
                    .copied()
                    .filter(|(m, _)| *m >= prec - SPAN.0 && *m <= prec + SPAN.1)
                    .collect()
            })
            .unwrap_or_default();
        let fits = if hr {
            fits_of(&want.formulas, z, &obs)
        } else {
            vec![]
        };
        Ok(answer(
            prec,
            &tol,
            &Facts {
                n_ms2,
                n_read: picks.len(),
                assumed: picks.iter().any(|p| p.assumed),
                pur: &pur,
                hr,
                ms1_rt: iso_pos.map(|j| round(ms1_rt[j], 4)),
                formulas: &want.formulas,
                fits: &fits,
            },
        ))
    }

    /// The product-ion scans of the precursor inside `rt` (at most `MAX_SCANS`, the nearest to its middle) and how many there were.
    fn ms2_picks(
        &mut self,
        ask: &Ask,
        (prec, half): (f64, f64),
        (ms1_rt, ms1_pol): (&[f64], &[i8]),
    ) -> Result<(Vec<Pick>, usize)> {
        let mut picks: Vec<Pick> = Vec::new();
        let mut unread = 0usize;
        if let Some(s2) = self.idx.section_of(LEVEL, self.pol) {
            let (ar, scans) = self.idx.arrays_scans(s2)?;
            for (j, &t) in ar.rt.iter().enumerate() {
                if ask.rt.is_some_and(|(a, b)| t < a || t > b) {
                    continue;
                }
                let Some(s) = scans.get(ar.scan_ids[j] as usize) else {
                    continue;
                };
                let p = s.ion(f64::NAN);
                if !p.is_finite() || (p - prec).abs() > half {
                    continue;
                }
                if ms1_rt.is_empty() {
                    // counted as an MS2 scan, but nothing to read its purity from
                    unread += 1;
                    continue;
                }
                // the MS1 scan before it, or the first after it when none lies before
                let after = ms1_rt.partition_point(|&x| x <= t);
                let same = |j: &usize| s.polarity == 0 || ms1_pol.get(*j) == Some(&s.polarity);
                let Some(ms1) = (0..after)
                    .rev()
                    .find(same)
                    .or_else(|| (after..ms1_rt.len()).find(same))
                else {
                    unread += 1;
                    continue;
                };
                let (window, assumed) = match s.iso {
                    Some(w) => (w, false),
                    None => ((p - ASSUMED_HALF, p + ASSUMED_HALF), true),
                };
                picks.push(Pick {
                    rt: t,
                    window,
                    assumed,
                    ms1,
                });
            }
        }
        let n = picks.len() + unread;
        if picks.len() > MAX_SCANS {
            let mid = ask.rt.map_or(f64::NAN, |(a, b)| (a + b) / 2.0);
            if mid.is_finite() {
                crate::sortc::slice_by(&mut picks, |a, b| {
                    (a.rt - mid).abs().total_cmp(&(b.rt - mid).abs())
                });
            }
            picks.truncate(MAX_SCANS);
        }
        Ok((picks, n))
    }

    /// The peaks of the MS1 scans the picks read, around the precursor and their windows, in one pass: (position of the scan, (m/z, intensity)).
    fn ms1_peaks(
        &mut self,
        si: usize,
        picks: &[Pick],
        prec: f64,
        n_scans: usize,
    ) -> Result<Vec<Ms1Peaks>> {
        let mut peaks: Vec<Ms1Peaks> = Vec::new();
        if picks.is_empty() {
            return Ok(peaks);
        }
        let mut lut = vec![u32::MAX; n_scans];
        let mut order: Vec<usize> = picks.iter().map(|p| p.ms1).collect();
        crate::sortc::slice_ord(&mut order);
        order.dedup();
        for (n, &j) in order.iter().enumerate() {
            lut[j] = n as u32;
            peaks.push((j, Vec::new()));
        }
        let (lo, hi) = picks.iter().fold((f64::MAX, f64::MIN), |a, p| {
            (a.0.min(p.window.0), a.1.max(p.window.1))
        });
        let (lo, hi) = (lo.min(prec - SPAN.0), hi.max(prec + SPAN.1));
        self.idx.each_peak_for(si, &lut, |c, mz, v| {
            if mz >= lo && mz <= hi && v > 0.0 {
                peaks[c].1.push((mz, v));
            }
        })?;
        Ok(peaks)
    }
}

/// How many isotope peaks above the precursor count as the target itself (spacing: `elements::C13_STEP / z`).
const ISO_PEAKS: u32 = 3;
/// Half-width (Da) around each isotope peak: wide enough for its fine structure (13C, 2H, 15N, 34S, 18O differ by a few mDa to 10 mDa).
const ISO_TOL: f64 = 0.012;

/// Purity of each scan: the intensity on the precursor and on its own isotope peaks (up to `ISO_PEAKS` above it, spaced by `C13_STEP / z`) over all of its
/// isolation window, in the MS1 scan read for it. A wide window that takes in the target's own isotopes is not read as co-isolation.
fn purities(picks: &[Pick], peaks: &[Ms1Peaks], prec: f64, half: f64, z: u32) -> Vec<f64> {
    let mut pur = Vec::new();
    for p in picks {
        let Some(v) = peaks.iter().find(|x| x.0 == p.ms1).map(|x| &x.1) else {
            continue;
        };
        let (own, total) = v
            .iter()
            .filter(|(m, _)| *m >= p.window.0 && *m <= p.window.1)
            .fold((0.0, 0.0), |a, (m, i)| {
                let target = (0..=ISO_PEAKS).any(|k| {
                    (m - prec - f64::from(k) * crate::elements::C13_STEP / f64::from(z)).abs()
                        <= if k == 0 { half } else { ISO_TOL }
                });
                (a.0 + if target { *i } else { 0.0 }, a.1 + i)
            });
        if total > 0.0 {
            pur.push(own / total);
        }
    }
    pur
}

/// The isotope score and missing peaks of each formula against the MS1 peaks (`None` without peaks or when the formula cannot be scored).
fn fits_of(formulas: &[String], z: i32, obs: &[(f64, f64)]) -> Vec<Option<(f64, usize)>> {
    let io = IsoOpts {
        r200: 0.0,
        sigma_ppm: PURITY_PPM,
        sigma_int: 0.1,
        min_rel: 1.0,
        noise_rel: 0.0,
        norm: "base",
    };
    formulas
        .iter()
        .map(|f| {
            let (counts, z) = ion_of(f, z)?;
            if obs.is_empty() {
                return None;
            }
            isotope_score(&counts, z, obs, &io)
                .ok()
                .map(|s| (round(s.score, 4), s.n_missing))
        })
        .collect()
}

/// An item of `formula=`: an ion formula (`C10H15N2O`, charge `z`) or a neutral formula with its adduct (`C10H14N2O@[M+H]+`: the atoms of the adduct are
/// added or taken away and the charge is the adduct's). `None` when the formula, the adduct or the atom count is not readable.
fn ion_of(item: &str, z: i32) -> Option<(Counts, i32)> {
    let (f, adduct) = match item.split_once('@') {
        Some((f, a)) => (f, Some(a)),
        None => (item, None),
    };
    let mut counts: Counts = parse_formula(f)
        .ok()?
        .into_iter()
        .map(|(e, n)| (e, n as i64))
        .collect();
    let Some(a) = adduct else {
        return Some((counts, z));
    };
    let (atoms, az) = adduct_atoms(a)?;
    for (e, n) in atoms {
        match counts.iter_mut().find(|c| c.0 == *e) {
            Some(c) => c.1 += n,
            None => counts.push((e.to_string(), *n)),
        }
    }
    counts.retain(|c| c.1 != 0);
    (counts.iter().all(|c| c.1 > 0) && !counts.is_empty()).then_some((counts, az))
}

/// What the scans said.
struct Facts<'a> {
    n_ms2: usize,
    n_read: usize,
    assumed: bool,
    pur: &'a [f64],
    hr: bool,
    ms1_rt: Option<f64>,
    formulas: &'a [String],
    fits: &'a [Option<(f64, usize)>],
}

fn answer(prec: f64, tol: &TolUsed, f: &Facts) -> ScanOut {
    let mut m = Out::default();
    m.raw("\"op\":\"checks\",\"precursor\":")
        .num(prec)
        .raw(",\"ms_level\":2,\"tolerance\":");
    tol.json(&mut m);
    m.raw(",\"purity_min\":")
        .num(PURITY_MIN)
        .raw(",\"window_assumed\":")
        .raw(if f.assumed { "true" } else { "false" });
    let mean = (!f.pur.is_empty()).then(|| f.pur.iter().sum::<f64>() / f.pur.len() as f64);
    let min = f.pur.iter().copied().reduce(f64::min);
    let n_chim = f.pur.iter().filter(|p| **p < PURITY_MIN).count();
    let verdict = match (f.n_ms2, mean) {
        (0, _) => "no_ms2",
        (_, None) => "no_ms1",
        (_, Some(p)) if p < PURITY_MIN => "chimeric",
        _ => "pure",
    };
    let mut s = Out::default();
    s.raw("{\"verdict\":").str(verdict).raw("}");
    let mut r = Out::default();
    r.raw("{\"n_ms2\":")
        .int(f.n_ms2 as i64)
        .raw(",\"n_read\":")
        .int(f.n_read as i64)
        .raw(",\"n_purity\":")
        .int(f.pur.len() as i64)
        .raw(",\"purity\":")
        .opt(mean.map(|v| round(v, 4)))
        .raw(",\"purity_min_scan\":")
        .opt(min.map(|v| round(v, 4)))
        .raw(",\"n_chimeric\":")
        .int(n_chim as i64)
        .raw(",\"window_assumed\":")
        .raw(if f.assumed { "true" } else { "false" })
        .raw(",\"ms1_rt\":")
        .opt(f.ms1_rt)
        .raw(",\"isotope_status\":")
        .str(match (f.hr, f.formulas.is_empty()) {
            (false, _) => "low_resolution",
            (true, true) => "no_formula",
            (true, false) => "ok",
        })
        .raw(",\"isotope\":[");
    for (i, name) in f.formulas.iter().enumerate() {
        let fit = f.fits.get(i).copied().flatten();
        if i > 0 {
            r.raw(",");
        }
        r.raw("{\"formula\":").str(name).raw(",\"score\":");
        r.opt(fit.map(|x| x.0)).raw(",\"n_missing\":");
        r.opt(fit.map(|x| x.1 as f64)).raw("}");
    }
    r.raw("]}");
    ScanOut {
        members: m.0,
        summary: s.0,
        n_bins: 1,
        rows: vec![r.0],
    }
}

#[cfg(test)]
#[path = "rawms2_checks_tests.rs"]
mod tests;
