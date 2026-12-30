//! MS2 exports of the features that have a spectrum: the MGF that FBMN reads (`FEATURE_ID` links a block to the row of the table) and the `.ms` of
//! SIRIUS 6. The spectra come from the caller (`ms2spec`): one per row of `Ctx::rows`, `None` where the row has none. Spectra and areas only; the
//! programs of the destination do their own search.

use std::fmt::Write as _;

use crate::export::Ctx;
use crate::export_write::{collect, write_fix, CHUNK};
use crate::flow_ms2::window_line;
use mzlab_core::specwrite::{intensity_decimals, proton_ion, sirius_feature, SiriusFeature};

/// The MS2 spectrum chosen for a row. Its precursor is the m/z of the row, the value measured over the whole peak.
#[derive(Debug, Clone, PartialEq)]
pub struct Ms2 {
    pub mz: Vec<f64>,
    pub it: Vec<f64>,
    /// Files in which the row has an MS2.
    pub files: u32,
    /// The charge its scans declare, without sign; 0: none, or not the same one.
    pub charge: u64,
    /// The scans it was made from: the file (its position in the table) and the native id.
    pub from: Vec<(u32, String)>,
    /// The m/z range all its scans isolated; `None` when one of them states none.
    pub window: Option<(f64, f64)>,
}

/// The charge of a row without its sign: the one its isotopes gave, else the one its MS2 scans declare, else 1.
fn charge(c: &Ctx, r: usize, s: &Ms2) -> u64 {
    let known = (!c.table.meta.is_empty()).then(|| c.table.meta.get(r).charge.unsigned_abs());
    match known {
        Some(z) if z > 0 => u64::from(z),
        _ => s.charge.max(1),
    }
}

fn peaks(out: &mut Lines, s: &Ms2) {
    let d = intensity_decimals(s.it.iter().copied());
    for (&m, &y) in s.mz.iter().zip(&s.it) {
        write_fix(&mut out.buf, m, 5);
        out.buf.push(' ');
        write_fix(&mut out.buf, y, d);
        out.buf.push('\n');
    }
}

/// Joins lines with `\n` (and a last one) and hands them to `emit` in pieces.
struct Lines<'a> {
    buf: String,
    emit: &'a mut dyn FnMut(&str),
}

impl Lines<'_> {
    fn new(emit: &mut dyn FnMut(&str)) -> Lines<'_> {
        Lines {
            buf: String::with_capacity(CHUNK + 1024),
            emit,
        }
    }
    fn push(&mut self, l: impl AsRef<str>) {
        self.buf.push_str(l.as_ref());
        self.buf.push('\n');
    }
    fn many<S: AsRef<str>>(&mut self, ls: impl IntoIterator<Item = S>) {
        ls.into_iter().for_each(|l| self.push(l));
    }
    fn flush(&mut self) {
        if self.buf.len() >= CHUNK {
            (self.emit)(&self.buf);
            self.buf.clear();
        }
    }
    fn end(mut self) {
        (self.emit)(&self.buf);
        self.buf.clear();
    }
}

/// MGF with one block per row that has a spectrum; the comment lines (`#`) say what table it comes from.
pub fn mgf(c: &Ctx, spectra: &[Option<Ms2>]) -> String {
    collect(|e| mgf_to(c, spectra, e))
}

/// `mgf` in pieces through `emit`.
pub fn mgf_to(c: &Ctx, spectra: &[Option<Ms2>], emit: &mut dyn FnMut(&str)) {
    mgf_with(c, spectra, None, false, emit);
}

/// The MGF of a unit-resolution table: the same blocks, with a comment that tells the destination the masses are nominal (chosen explicitly, never by default).
pub fn mgf_unit(c: &Ctx, spectra: &[Option<Ms2>]) -> String {
    collect(|e| mgf_unit_to(c, spectra, e))
}

/// `mgf_unit` in pieces through `emit`.
pub fn mgf_unit_to(c: &Ctx, spectra: &[Option<Ms2>], emit: &mut dyn FnMut(&str)) {
    mgf_with(c, spectra, Some(UNIT_NOTE), false, emit);
}

const UNIT_NOTE: &str = "# unit resolution, tolerance 0.5 Da";

/// The MGF a library search reads (`table.match`): the id of the row is the `ACCESSION`, the name of a query, and the `TITLE` says the scans of the spectrum,
/// `FILE:NATIVE ID` joined by `|`.
pub fn rows_to(c: &Ctx, spectra: &[Option<Ms2>], unit: bool, emit: &mut dyn FnMut(&str)) {
    mgf_with(c, spectra, unit.then_some(UNIT_NOTE), true, emit);
}

/// The longest title that `mzlab-lib` keeps whole (its `MAX_FIELD_BYTES`).
const MAX_TITLE: usize = 2048;

/// Fill `buf` with the scans of a spectrum joined by `|`; empty when any lacks a native id or the result exceeds `MAX_TITLE`.
fn scans_into(buf: &mut String, c: &Ctx, s: &Ms2) {
    buf.clear();
    for (i, (k, id)) in s.from.iter().enumerate() {
        let Some(sample) = c.samples.get(*k as usize) else {
            buf.clear();
            return;
        };
        if id.is_empty() {
            buf.clear();
            return;
        }
        let add = usize::from(i > 0) + sample.file.len() + 1 + id.len();
        if buf.len() + add > MAX_TITLE {
            buf.clear();
            return;
        }
        if i > 0 {
            buf.push('|');
        }
        buf.push_str(&sample.file);
        buf.push(':');
        buf.push_str(id);
    }
}

fn mgf_with(
    c: &Ctx,
    spectra: &[Option<Ms2>],
    note: Option<&str>,
    rows: bool,
    emit: &mut dyn FnMut(&str),
) {
    let (sign, ionmode) = if c.polarity < 0 {
        ('-', "Negative")
    } else {
        ('+', "Positive")
    };
    let id_key = if rows { "ACCESSION" } else { "FEATURE_ID" };
    let mut out = Lines::new(emit);
    out.many(c.header());
    out.many(note);
    let mut title = String::new();
    for (&r, s) in c.rows().iter().zip(spectra) {
        let Some(s) = s.as_ref().filter(|s| !s.mz.is_empty()) else {
            continue;
        };
        let id = c.table.id(r);
        let z = charge(c, r, s);
        let _ = writeln!(
            out.buf,
            "BEGIN IONS\n{id_key}={id}\nPEPMASS={:.4}\nSCANS={id}",
            c.table.mz[r]
        );
        if rows {
            scans_into(&mut title, c, s);
            if !title.is_empty() {
                out.buf.push_str("TITLE=");
                out.buf.push_str(&title);
                out.buf.push('\n');
            }
        }
        let _ = writeln!(
            out.buf,
            "RTINSECONDS={:.2}\nCHARGE={z}{sign}\nMSLEVEL=2\nIONMODE={ionmode}",
            c.table.rt[r] * 60.0
        );
        if rows
            && let Some(line) = s
                .window
                .and_then(|w| window_line(c.table.mz[r], Some(z as i64), w))
        {
            out.push(line);
        }
        if s.files > 0 {
            let _ = writeln!(out.buf, "MERGED_ACROSS_N_SAMPLES={}", s.files);
        }
        peaks(&mut out, s);
        out.buf.push_str("END IONS\n");
        out.flush();
    }
    out.end();
}

/// SIRIUS 6 `.ms`: one compound per row with a spectrum, named after the row (`feature_<id>`), no formula (SIRIUS finds it); the block is `specwrite::sirius_feature`, which the mzFinder table export writes too.
pub fn sirius(c: &Ctx, spectra: &[Option<Ms2>]) -> String {
    collect(|e| sirius_to(c, spectra, e))
}

/// `sirius` in pieces through `emit`.
pub fn sirius_to(c: &Ctx, spectra: &[Option<Ms2>], emit: &mut dyn FnMut(&str)) {
    let mut out = Lines::new(emit);
    out.push(mzlab_core::specwrite::SIRIUS_HEADER);
    out.many(c.header());
    let mut peaks_buf: Vec<(f64, f64)> = Vec::new();
    let mut name_buf = String::new();
    for (&r, s) in c.rows().iter().zip(spectra) {
        let Some(s) = s.as_ref().filter(|s| !s.mz.is_empty()) else {
            continue;
        };
        peaks_buf.clear();
        peaks_buf.extend(s.mz.iter().copied().zip(s.it.iter().copied()));
        name_buf.clear();
        let _ = write!(name_buf, "feature_{}", c.table.id(r));
        sirius_feature(
            &mut out.buf,
            &SiriusFeature {
                name: &name_buf,
                mass: c.table.mz[r],
                ion: &proton_ion(c.polarity < 0, charge(c, r, s)),
                rt_min: Some(c.table.rt[r]),
                ms1: &[],
                ms2: &peaks_buf,
            },
        );
        out.flush();
    }
    out.end();
}
