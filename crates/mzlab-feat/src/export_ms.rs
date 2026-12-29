//! MS2 exports of the features that have a spectrum: the MGF that FBMN reads (`FEATURE_ID` links a block to the row of the table) and the `.ms` of
//! SIRIUS 6. The spectra come from the caller (`ms2spec`): one per row of `Ctx::rows`, `None` where the row has none. Spectra and areas only; the
//! programs of the destination do their own search.

use crate::export::{fix, Ctx};
use crate::export_write::{collect, CHUNK};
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
    for (m, y) in s.mz.iter().zip(&s.it) {
        out.push(format!("{} {}", fix(*m, 5), fix(*y, d)));
    }
}

/// Joins lines with `\n` (and a last one) and hands them to `emit` in pieces.
struct Lines<'a> {
    buf: String,
    emit: &'a mut dyn FnMut(&str),
}

impl Lines<'_> {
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

/// The scans of a spectrum as one text; empty when one of them has no native id or when it is too long.
fn scans(c: &Ctx, s: &Ms2) -> String {
    let one = |(k, id): &(u32, String)| {
        let file = &c.samples.get(*k as usize)?.file;
        (!id.is_empty()).then(|| format!("{file}:{id}"))
    };
    let all: Option<Vec<String>> = s.from.iter().map(one).collect();
    // a reader cuts a longer title, and half an id is another scan
    Some(all.unwrap_or_default().join("|"))
        .filter(|t| t.len() <= MAX_TITLE)
        .unwrap_or_default()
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
    let mut out = Lines {
        buf: String::new(),
        emit,
    };
    out.many(c.header());
    out.many(note);
    for (&r, s) in c.rows().iter().zip(spectra) {
        let Some(s) = s.as_ref().filter(|s| !s.mz.is_empty()) else {
            continue;
        };
        let id = c.table.id(r);
        out.many([
            "BEGIN IONS".to_string(),
            format!("{}={id}", if rows { "ACCESSION" } else { "FEATURE_ID" }),
            format!("PEPMASS={:.4}", c.table.mz[r]),
            format!("SCANS={id}"),
        ]);
        let from = if rows { scans(c, s) } else { String::new() };
        out.many((!from.is_empty()).then(|| format!("TITLE={from}")));
        out.many([
            format!("RTINSECONDS={:.2}", c.table.rt[r] * 60.0),
            format!("CHARGE={}{sign}", charge(c, r, s)),
            "MSLEVEL=2".to_string(),
            format!("IONMODE={ionmode}"),
        ]);
        if rows {
            let z = charge(c, r, s) as i64;
            out.many((s.window).and_then(|w| window_line(c.table.mz[r], Some(z), w)));
        }
        if s.files > 0 {
            out.push(format!("MERGED_ACROSS_N_SAMPLES={}", s.files));
        }
        peaks(&mut out, s);
        out.push("END IONS");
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
    let mut out = Lines {
        buf: String::new(),
        emit,
    };
    out.push(mzlab_core::specwrite::SIRIUS_HEADER);
    out.many(c.header());
    for (&r, s) in c.rows().iter().zip(spectra) {
        let Some(s) = s.as_ref().filter(|s| !s.mz.is_empty()) else {
            continue;
        };
        let peaks: Vec<(f64, f64)> = s.mz.iter().copied().zip(s.it.iter().copied()).collect();
        sirius_feature(
            &mut out.buf,
            &SiriusFeature {
                name: &format!("feature_{}", c.table.id(r)),
                mass: c.table.mz[r],
                ion: &proton_ion(c.polarity < 0, charge(c, r, s)),
                rt_min: Some(c.table.rt[r]),
                ms1: &[],
                ms2: &peaks,
            },
        );
        out.flush();
    }
    out.end();
}
