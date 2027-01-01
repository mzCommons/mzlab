//! The native index build and the counters it reports its progress with: a reader that counts the scans it decodes (`Scans`) and a `Read` that counts bytes
//! (`Counted`). They forward everything and only tell a `Pace` (`mzlab_core::pace`) how far the job is, so the index made is the same bytes. The `Gate` is
//! what a live run (`flow_live.rs`) hands a job: the flag that cancels it and where it tells its progress; the readers and writers below stop with
//! `err.flow.cancelled` at the next piece once the flag is up, and are the very same bytes while it is down.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzidx::build_mzml_late;
use mzlab_core::mzidx_par;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, SPECTRUM_DAMAGED};
use mzlab_core::upload::{
    index_reader_with, prepare_counted, probe, with_parallel_prints, without_sha1,
};

use crate::{flow_set, io};

use mzlab_core::mzml::{Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, SpectrumExtra};
use mzlab_core::pace::Pace;
use mzlab_core::readers::{ChromatogramEntry, Field, Format, Reader, Sample, ScanEntry};

/// The flag that cancels a live job (none: a job of `flow run`).
pub(crate) type Stop = Option<Arc<AtomicBool>>;

/// Tells the share done (0 to 1) of the job.
pub(crate) type Report = Arc<dyn Fn(f64) + Send + Sync>;

pub(crate) fn cancelled() -> Error {
    Error::new("err.flow.cancelled")
}

fn up(stop: &Stop) -> bool {
    stop.as_ref().is_some_and(|f| f.load(Ordering::Relaxed))
}

/// What a live run gives a job: its cancel flag and where it reports. `Gate::none()` is a job with neither.
#[derive(Clone, Default)]
pub(crate) struct Gate {
    pub(crate) stop: Stop,
    pub(crate) report: Option<Report>,
}

impl Gate {
    pub(crate) fn none() -> Gate {
        Gate::default()
    }

    pub(crate) fn stopped(&self) -> bool {
        up(&self.stop)
    }

    /// The `(done, total)` callback of the job: the share done goes to `report`.
    pub(crate) fn pace(&self) -> impl FnMut(usize, usize) + '_ {
        move |d, t| {
            if let Some(r) = &self.report {
                r(if t == 0 { 1.0 } else { d as f64 / t as f64 });
            }
        }
    }
}

/// What a live run knows about the jobs it runs: the gate of each.
pub(crate) trait Watch: Send + Sync {
    fn gate(&self, instance: &str, item: Option<&str>) -> Gate;
}

/// A file (or any reader or writer) that fails with `err.flow.cancelled` once the flag is up; the bytes that go through are untouched.
pub(crate) struct Stopping<T> {
    inner: T,
    stop: Stop,
}

impl<T> Stopping<T> {
    pub(crate) fn new(inner: T, stop: Stop) -> Self {
        Stopping { inner, stop }
    }

    fn check(&self) -> std::io::Result<()> {
        match up(&self.stop) {
            true => Err(std::io::Error::other("cancelled")),
            false => Ok(()),
        }
    }
}

impl<T: Read> Read for Stopping<T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.check()?;
        self.inner.read(buf)
    }
}

impl<T: Write> Write for Stopping<T> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.check()?;
        self.inner.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// An index being read by a detection: stops at the next read once the flag is up and reports the share of the file read, as far as 99 % (the job
/// reads parts again after the first pass, so the end is the job's own).
pub(crate) struct Gated<R> {
    inner: R,
    gate: Gate,
    size: u64,
    read: u64,
    pct: u64,
}

impl<R> Gated<R> {
    pub(crate) fn new(inner: R, gate: &Gate, size: u64) -> Self {
        Gated {
            inner,
            gate: gate.clone(),
            size,
            read: 0,
            pct: 0,
        }
    }
}

impl<R: ReadAt> ReadAt for Gated<R> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        if self.gate.stopped() {
            return Err(cancelled());
        }
        self.inner.read_at(off, buf)?;
        self.read += buf.len() as u64;
        let pct = (self.read.min(self.size) * 99 / self.size.max(1)).min(99);
        if pct > self.pct {
            self.pct = pct;
            if let Some(r) = &self.gate.report {
                r(pct as f64 / 100.0);
            }
        }
        Ok(())
    }
}

type Late = Box<dyn FnMut() -> Result<String>>;

/// The scan table of an mzML and, when its fingerprints are not known, the function that gives the `source` object once a second thread has taken
/// them (the index is built meanwhile); without threads the fingerprints are taken at once.
fn prepare_unknown(
    path: &Path,
    file: &mut File,
    size: u64,
    name: &str,
) -> Result<(mzlab_core::mzidx::ScanTable, Losses, Option<Late>)> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (table, losses, late) = mzlab_core::upload::prepare_late_counted(
            file,
            File::open(path).map_err(io)?,
            size,
            name,
        )?;
        Ok((table, losses, Some(Box::new(late))))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        let (p, losses) = prepare_counted(file, size, name, None, None)?;
        Ok((p.table, losses, None))
    }
}

/// An mzML with MS-Numpress arrays or in UTF-16 or Latin (`mzml-enc`): the scan table of the core reader refuses it, so it goes through the reader `mzml-numpress` of the registry, the one the
/// site's module and the app use.
fn is_numpress_mzml(path: &Path) -> bool {
    let Ok(f) = File::open(path) else {
        return false;
    };
    let Ok(dim) = f.metadata().map(|m| m.len()) else {
        return false;
    };
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut fs = FileSet {
        members: vec![Member {
            name,
            dim,
            data: Box::new(f),
            sha1: None,
        }],
    };
    mzlab_lettori::riconosci(&mut fs).is_some_and(|v| matches!(v.id, "mzml-numpress" | "mzml-enc"))
}

/// True when the index of `path` comes from its mzML text (scan rows by offset), not from a reader (scan rows by number).
pub(crate) fn reads_as_mzml(path: &Path) -> bool {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_lowercase());
    !path.is_dir() && name.ends_with(".mzml") && !is_numpress_mzml(path)
}

/// The `.mzidx` of one file (an mzML, or the sample `label` of any dataset a reader takes) at `idx`.
pub(crate) fn build_index_of(path: &Path, label: &str, idx: &Path, budget: usize) -> Result<()> {
    crate::idx_cache::through(path, label, idx, budget)
}

fn index_source_name(path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    std::fs::metadata(path).map_err(|e| {
        Error::new("err.flow.io").with("detail", format!("{}: {e}", path.display()))
    })?;
    Ok(name)
}

/// `build_index_of` telling `step(done, total)` how far pass 1 has got (scans of the sample, bytes of an mzML), at most once per 1 %; same bytes with any
/// `step`. With the flag `stop` up the build ends at the next piece it reads (the file at `idx` is then partial: the caller removes it).
pub(crate) fn build_index_with(
    path: &Path,
    label: &str,
    idx: &Path,
    budget: usize,
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Losses> {
    let name = index_source_name(path)?;
    let source = crate::flow_base::Source::open(path)?;
    let as_mzml = reads_as_mzml(path);
    let built = index_steady(path, &name, label, idx, budget, step, stop, as_mzml);
    // a file another program is still writing fails in many ways (more spectra than counted, a cut block): the change of the file is the cause to tell
    if built.is_ok() || !up(stop) {
        source.check_grown()?;
    }
    let lost = built?;
    // said by the reading commands (exit 3); an mzML has already printed its own line
    crate::partial_read::record(&name, &lost, as_mzml);
    Ok(lost)
}

/// The build itself, for a file that stays as it is meanwhile (`build_index_with` checks that it did).
#[allow(clippy::too_many_arguments)]
fn index_steady(
    path: &Path,
    name: &str,
    label: &str,
    idx: &Path,
    budget: usize,
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
    as_mzml: bool,
) -> Result<Losses> {
    let mut pace = mzlab_core::pace::Pace::new(step);
    let mut out = File::create(idx).map_err(io)?;
    let lost = if as_mzml {
        let size = std::fs::metadata(path).map_err(io)?.len();
        let mut file = File::open(path).map_err(io)?;
        let (table, losses, mut late) = match flow_set::known_sha(path) {
            Some(sha) => {
                let known = Some((sha, probe(&mut file, size)?));
                let (p, losses) = prepare_counted(&mut file, size, name, known, None)?;
                (p.table, losses, None)
            }
            None => prepare_unknown(path, &mut file, size, name)?,
        };
        // a cut file or a wrong count is told now; the damaged spectra only once the arrays have been decoded (below)
        if losses.cause != SPECTRUM_DAMAGED
            && let Some(message) = losses.report(Path::new(&crate::partial_read::said_name(name)))
        {
            crate::partial_read::say_once(&message);
        }
        // the peaks that do not fit in `budget` go to a scratch file, so the mzML is decoded once and not once per round
        let scratch_path = idx.with_extension("mzidx.scratch");
        let mut scratch = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&scratch_path)
            .map_err(io)?;
        let built = build_mzml_late(
            &table,
            BufReader::new(
                Counted::new(File::open(path).map_err(io)?, size, &mut pace).stopping(stop),
            ),
            &mut out,
            budget,
            Some(&mut scratch),
            late.as_mut()
                .map(|l| l as &mut dyn FnMut() -> Result<String>),
        );
        drop(scratch);
        let _ = std::fs::remove_file(&scratch_path);
        // the arrays the parse could not decode: counted with the headers the table could not read (`Losses::with_damaged_total`)
        let built = built?;
        let losses = losses
            .with_damaged_total(built.damaged, built.damaged_traces)
            .with_rewidth(built.rewidth);
        if losses.cause == SPECTRUM_DAMAGED
            && let Some(message) = losses.report(Path::new(&crate::partial_read::said_name(name)))
        {
            crate::partial_read::say_once(&message);
        } else if let Some(message) =
            losses.width_notice(Path::new(&crate::partial_read::said_name(name)))
        {
            crate::partial_read::say_once(&message);
        }
        losses
    } else {
        index_reader(path, label, idx, &mut out, budget, &mut pace, stop)?
    };
    pace.at(1, 1);
    Ok(lost)
}

// the index through a reader of the registry, on the threads the format allows
#[path = "flow_pace_reader.rs"]
mod reader;
use reader::index_reader;

/// A reader that tells `pace` how many scans of sample `c` it has decoded (as many as the sample has in pass 1; a later pass counts past the total and is clamped).
pub struct Scans<'a, 'b> {
    l: Box<dyn Reader>,
    c: usize,
    n: usize,
    done: usize,
    pace: &'a mut Pace<'b>,
    stop: Stop,
}

impl<'a, 'b> Scans<'a, 'b> {
    pub fn new(mut l: Box<dyn Reader>, c: usize, pace: &'a mut Pace<'b>) -> Self {
        let n = l.index_rows(c).map_or(0, |v| v.len());
        pace.at(0, n);
        Scans {
            l,
            c,
            n,
            done: 0,
            pace,
            stop: None,
        }
    }

    /// The reader fails with `err.flow.cancelled` at the next scan once `stop` is up.
    pub(crate) fn stopping(mut self, stop: &Stop) -> Self {
        self.stop = stop.clone();
        self
    }

    fn gone(&self) -> Result<()> {
        match up(&self.stop) {
            true => Err(cancelled()),
            false => Ok(()),
        }
    }

    fn count(&mut self, c: usize) {
        if c == self.c {
            self.done += 1;
            self.pace.at(self.done, self.n);
        }
    }
}

#[rustfmt::skip]
impl Reader for Scans<'_, '_> {
    fn format(&self) -> Format { self.l.format() }
    fn worker_cache_bytes(&self) -> usize { self.l.worker_cache_bytes() }
    fn samples(&self) -> &[Sample] { self.l.samples() }
    fn unindexed(&self) -> (usize, usize) { self.l.unindexed() }
    fn index(&mut self, c: usize) -> mzlab_core::Result<&[ScanEntry]> { self.l.index(c) }
    fn index_rows(&mut self, c: usize) -> mzlab_core::Result<&[ScanEntry]> { self.l.index_rows(c) }
    fn scan(&mut self, c: usize, k: usize) -> mzlab_core::Result<Spectrum> { self.gone()?; let s = self.l.scan(c, k); self.count(c); s }
    fn scan_data(&mut self, c: usize, k: usize) -> mzlab_core::Result<Spectrum> { self.gone()?; let s = self.l.scan_data(c, k); self.count(c); s }
    fn scan_profile(&mut self, c: usize, k: usize) -> mzlab_core::Result<Option<Spectrum>> { self.l.scan_profile(c, k) }
    fn decoded_elsewhere(&mut self, c: usize, k: usize, s: &Spectrum) -> mzlab_core::Result<()> { self.gone()?; self.count(c); self.l.decoded_elsewhere(c, k, s) }
    fn scan_header(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<Field>> { self.l.scan_header(c, k) }
    fn chromatograms(&mut self, c: usize) -> mzlab_core::Result<Vec<ChromatogramEntry>> { self.l.chromatograms(c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> mzlab_core::Result<Chromatogram> { self.l.chromatogram(c, id) }
    fn dad_map(&mut self, c: usize) -> mzlab_core::Result<Option<String>> { self.l.dad_map(c) }
    fn dad_spectrum(&mut self, c: usize, rt0: f64, rt1: f64) -> mzlab_core::Result<Option<String>> { self.l.dad_spectrum(c, rt0, rt1) }
    fn dad_wavelength(&mut self, c: usize, nm0: f64, nm1: f64) -> mzlab_core::Result<Option<String>> { self.l.dad_wavelength(c, nm0, nm1) }
    fn dad_propose(&mut self, c: usize, rt0: f64, rt1: f64) -> mzlab_core::Result<Option<String>> { self.l.dad_propose(c, rt0, rt1) }
    fn method(&mut self, c: usize) -> mzlab_core::Result<String> { self.l.method(c) }
    fn mzml_header(&mut self, c: usize) -> mzlab_core::Result<Option<Header>> { self.l.mzml_header(c) }
    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra { self.l.extra_mzml(s) }
    fn scan_extra(&mut self, c: usize, k: usize, s: &Spectrum) -> SpectrumExtra { self.l.scan_extra(c, k, s) } fn row_extra(&mut self, c: usize, k: usize, s: &Spectrum) -> SpectrumExtra { self.l.row_extra(c, k, s) }
    fn not_carried(&self) -> &'static [(&'static str, &'static str)] { self.l.not_carried() }
    fn missing(&mut self, c: usize) -> usize { self.l.missing(c) }
    fn centroids_note(&self, c: usize) -> Option<String> { self.l.centroids_note(c) }
    fn refused(&mut self, c: usize) -> Option<mzlab_core::Error> { self.l.refused(c) }
    fn losses(&mut self, c: usize) -> mzlab_core::Result<mzlab_core::readers::Losses> { self.l.losses(c) }
    fn variant(&mut self, c: usize) -> bool { self.l.variant(c) }
}

/// A `Read` that tells `pace` how many of the `size` bytes of the file it has handed out.
pub(crate) struct Counted<'a, 'b, R> {
    r: R,
    size: usize,
    read: usize,
    pace: &'a mut Pace<'b>,
    stop: Stop,
}

impl<'a, 'b, R> Counted<'a, 'b, R> {
    pub(crate) fn new(r: R, size: u64, pace: &'a mut Pace<'b>) -> Self {
        Counted {
            r,
            size: size as usize,
            read: 0,
            pace,
            stop: None,
        }
    }

    /// The reader fails at the next read once `stop` is up.
    pub(crate) fn stopping(mut self, stop: &Stop) -> Self {
        self.stop = stop.clone();
        self
    }
}

impl<R: Seek> Seek for Counted<'_, '_, R> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let at = self.r.seek(to)?;
        self.read = at as usize;
        Ok(at)
    }
}

impl<R: Read> Read for Counted<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if up(&self.stop) {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.r.read(buf)?;
        self.read += n;
        self.pace.at(self.read, self.size);
        Ok(n)
    }
}
