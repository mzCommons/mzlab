//! A profile mzML already in the browser -> a copy with one point per peak (`MS:1000035`): the original is read twice (parameters first, then the spectra one at a time) and never held.
//! Spectra that are already centroids and every chromatogram are copied as they are; every scan keeps what its header says (charge, window, activation, energy, ...).

use std::io::{Read, Write};

use super::head::{head_text, header_of};
use super::{centroids, estimate_run, Buf, Estimate, Params, MERGED, SATURATED, SURVEY_SAMPLE};
use crate::error::Result;
use crate::mzml::{self, Item};
use crate::mzmlsrm::ChromTerms;
use crate::mzmlwrite::{Header, MzmlWriter, Options, SpectrumExtra};
use crate::readers::Losses;
use crate::scantable::Sharp;

/// The f32 copy of a value written as f64 (`Spectrum::intensity` next to `wide`).
#[allow(clippy::cast_possible_truncation)]
fn narrow(x: f64) -> f32 {
    x as f32
}

/// Kept for the estimate: the profile scans among equally spaced spectra of `n`, the ones `readers_centroids::stima_profile` asks a reader for, so a
/// file and the mzML written from it get the same parameters. The spectra are all of them (at most 64 are taken) or the survey ones alone
/// (`SURVEY_SAMPLE`). The first profile scan met outside the sample is kept too, for a file with none inside it.
struct Sample {
    n: usize,
    most: usize,
    survey: bool,
    places: usize,
    seen: usize,
    scans: Vec<(Vec<f64>, Vec<f64>)>,
    first: Option<mzml::Spectrum>,
    sharp: Sharp,
}

impl Sample {
    fn new(n: usize, most: usize, survey: bool) -> Sample {
        Sample {
            n,
            most,
            survey,
            places: 0,
            seen: 0,
            scans: Vec::new(),
            first: None,
            sharp: Sharp::default(),
        }
    }

    fn keep(&mut self, s: &mzml::Spectrum) {
        self.sharp.add(s);
        let y = (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect();
        self.scans.push((s.mz.clone(), y));
    }

    fn push(&mut self, s: &mzml::Spectrum) {
        if self.survey && s.level > 1 {
            return;
        }
        let m = self.n.min(self.most);
        let picked = self.places < m && self.seen == self.places * self.n / m;
        self.places += usize::from(picked);
        self.seen += 1;
        if s.profile && picked {
            self.keep(s);
        } else if s.profile && self.scans.is_empty() && self.first.is_none() {
            self.first = Some(s.clone());
        }
    }

    fn estimate(self, h: &Header) -> Result<Estimate> {
        let Sample { scans, sharp, .. } = self;
        let refs: Vec<(&[f64], &[f64])> = scans
            .iter()
            .map(|(a, b)| (a.as_slice(), b.as_slice()))
            .collect();
        estimate_run(&refs, || Ok(sharp.high(h)))
    }
}

/// The estimate of the centroids from the profile scans of the file `open()` gives, with the header `h` and `declared` spectra in its list (`None`: there is
/// no profile scan), and the number of spectra. A list that declares another number than it holds is read again with the number it holds. A sample that
/// gives no width is followed by one of the survey scans, which replaces it when it measures one.
fn params_of<R: Read>(
    open: &mut impl FnMut() -> Result<R>,
    h: &Header,
    declared: usize,
) -> Result<(Option<Estimate>, usize)> {
    let mut read = |mut sample: Sample| -> Result<(Sample, usize)> {
        let mut surveys = 0;
        mzml::parse(open()?, |item| {
            if let Item::Spectrum(s) = item {
                surveys += usize::from(s.level <= 1);
                sample.push(&s);
            }
        })?;
        Ok((sample, surveys))
    };
    let (mut sample, mut surveys) = read(Sample::new(declared, 64, false))?;
    let count = sample.seen;
    if count != declared {
        (sample, surveys) = read(Sample::new(count, 64, false))?;
    }
    if sample.scans.is_empty() {
        let Some(s) = sample.first.take() else {
            return Ok((None, count));
        };
        sample.keep(&s);
    }
    let mut e = sample.estimate(h)?;
    if e.peaks == 0 && surveys > 0 {
        let (wide, _) = read(Sample::new(surveys, SURVEY_SAMPLE, true))?;
        if !wide.scans.is_empty() {
            let again = wide.estimate(h)?;
            if again.peaks > 0 {
                e = again;
            }
        }
    }
    Ok((Some(e), count))
}

/// Values that replace what the estimate finds from the file; `None` keeps the estimate (the `spectra.centroid` step of the Flow).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Over {
    /// FWHM of a peak, Da.
    pub fwhm: Option<f64>,
    /// Threshold in sigma.
    pub threshold: Option<f64>,
}

impl Over {
    /// Writes the given values into the estimated parameters `p`.
    pub fn apply(&self, p: &mut Params) {
        if let Some(w) = self.fwhm {
            // a width given in the plan holds for every m/z
            p.w = w;
            p.wm = None;
        }
        p.k = self.threshold.unwrap_or(p.k);
    }
}

/// Writes `name` as a centroid mzML. `open()` gives the file from its start (called three times: the header, parameters and count, the spectra; once more when the spectrum list declares a wrong count, and once more when the first sample gives no width); `progress(done, total)` after every few spectra, `total` = spectra of the file.
/// Returns false when the file has no profile spectrum (nothing was written).
pub fn mzml_to_centroids<R: Read, W: Write>(
    open: impl FnMut() -> Result<R>,
    out: W,
    name: &str,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<bool> {
    Ok(mzml_to_centroids_with(open, out, name, Over::default(), progress)?.is_some())
}

/// `mzml_to_centroids` with `over` applied to the estimated parameters; returns the estimate with the parameters used (`peaks` 0: the width is the
/// fallback, not measured), `None` when the file has no profile spectrum.
pub fn mzml_to_centroids_with<R: Read, W: Write>(
    open: impl FnMut() -> Result<R>,
    out: W,
    name: &str,
    over: Over,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<Estimate>> {
    mzml_to_centroids_read(open, out, name, over, progress).map(|(e, _)| e)
}

/// `mzml_to_centroids_with` that also says what the read of the input lost: the file written is whole even when the input is cut, so its caller
/// has to tell. A file with no profile scan is not read through here and loses nothing of its own.
pub fn mzml_to_centroids_read<R: Read, W: Write>(
    mut open: impl FnMut() -> Result<R>,
    out: W,
    name: &str,
    over: Over,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(Option<Estimate>, Losses)> {
    let (head, declared) = head_text(open()?)?;
    let original = header_of(&head, name);
    let (e, count) = params_of(&mut open, &original.header, declared)?;
    let Some(mut e) = e else {
        return Ok((None, Losses::complete(0)));
    };
    over.apply(&mut e.params);
    let p = &e.params;
    let mut flagged = (0, 0);
    // indexed, like every converted file: offsets of each spectrum and chromatogram and the SHA-1 of the file
    let mut w = MzmlWriter::indicizzato(out, &original.header, Options::default())?;
    let mut buf = Buf::default();
    let mut chroms = Vec::new();
    let mut terms = ChromTerms::default();
    let mut done = 0;
    let mut failed = None;
    progress(0, count);
    if count > 0 {
        w.open_spectra(count)?;
    }
    let mut extras = Vec::new();
    let mut said = SpectrumExtra::default();
    let lost = mzml::parse_whole(open()?, |item| {
        if failed.is_some() {
            return;
        }
        match item {
            Item::Spectrum(mut s) => {
                let was_profile = s.profile;
                if was_profile {
                    reduce(&mut s, p, &mut buf, &mut flagged);
                }
                // the extra arrays follow their peaks: a reduced spectrum has other peaks, so they are left out then
                let arrays = std::mem::take(&mut extras);
                let extra = SpectrumExtra {
                    arrays: if was_profile { Vec::new() } else { arrays },
                    ..std::mem::take(&mut said)
                };
                if let Err(e) = w.spectrum_with(&s, &extra) {
                    failed = Some(e);
                }
                done += 1;
                if done % 32 == 0 {
                    progress(done, count);
                }
            }
            Item::Terms(t) => terms = t,
            Item::Chromatogram(c) => chroms.push((c, std::mem::take(&mut terms))),
            Item::Extra(e) => extras.push(e),
            Item::Header(h) => {
                said = h.extra;
                said.ic = original.config(h.ic.as_deref());
            }
            Item::Analyzer(_) | Item::Mobility(_) | Item::Damaged { .. } | Item::Rewidth => {}
        }
    })?;
    if let Some(e) = failed {
        return Err(e);
    }
    progress(count, count);
    if count > 0 {
        w.close_spectra()?;
    }
    w.chromatogram_list(&chroms)?;
    w.finish()?;
    let e = Estimate {
        merged: flagged.0,
        saturated: flagged.1,
        ..e
    };
    Ok((Some(e), lost))
}

/// Profile scan `s` as its centroids, adding to `flagged` its centroids flagged (merged, saturated).
pub(super) fn reduce(
    s: &mut mzml::Spectrum,
    p: &super::Params,
    buf: &mut Buf,
    flagged: &mut (usize, usize),
) {
    let y: Vec<f64> = (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect();
    let c = centroids(&s.mz, &y, p, buf);
    flagged.0 += c.iter().filter(|c| c.flags & MERGED != 0).count();
    flagged.1 += c.iter().filter(|c| c.flags & SATURATED != 0).count();
    s.mz = c.iter().map(|c| c.mz).collect();
    let v: Vec<f64> = c.iter().map(|c| c.value).collect();
    s.intensity = v.iter().map(|&x| narrow(x)).collect();
    s.wide = Some(v);
    s.profile = false;
}
