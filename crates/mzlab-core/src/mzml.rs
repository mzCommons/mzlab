//! mzML reader driven by events (quick-xml) over any `Read`: the browser feeds blocks, the desktop a memory map.
//! Spectra: level, RT (minutes), polarity, precursor, filter string, m/z `f64`, intensity `f32`. Chromatograms: TIC/BPC/SRM/PDA.
//! Numpress is not supported (an error with a key, as in the Python reader).

use crate::mzmlarray::{decode_array, Inflate, Want};
mod build;
pub(crate) use build::{decode_head, trace, unit_of};
pub(crate) mod help;
mod trace;
use trace::{finish_chromatogram, trace_points};
mod peaks;
#[cfg(test)]
pub(crate) mod tests_damaged;
#[cfg(test)]
mod tests_head;
#[cfg(test)]
mod tests_resync;
#[cfg(test)]
mod tests_width;
use crate::numarray::Num;
use crate::spechead::{self, tags::local};
pub use help::courier::{Corriere, Decodificatore};
use help::Decode;
use std::borrow::Cow;
use std::io::{BufReader, Read};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::{Error, Result};
use crate::readers::Losses;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spectrum {
    pub index: usize,
    pub id: String,
    pub level: u8,
    /// Retention time in minutes.
    pub rt: f64,
    /// +1, -1 or 0 (not said).
    pub polarity: i8,
    pub profile: bool,
    pub filter: String,
    /// Selected ion m/z, or the isolation target when the file has no selected ion.
    pub precursor: Option<f64>,
    pub mz: Vec<f64>,
    pub intensity: Vec<f32>,
    /// The intensities with the precision of the file, only when it stores them as 64-bit (`None`: `intensity` as `f64` is exact).
    pub wide: Option<Vec<f64>>,
}

/// The kind of a mobility array or scan attribute from its accession: `k0` (inverse reduced), `ms` (drift time) or `` (generic); `None` for any other accession.
pub fn mobility_of(acc: &str) -> Option<&'static str> {
    match acc {
        "MS:1002815" | "MS:1003006" | "MS:1003008" | "MS:1003155" => Some("k0"),
        "MS:1002476" | "MS:1002477" | "MS:1003153" | "MS:1003156" => Some("ms"),
        "MS:1002816" | "MS:1003007" | "MS:1003154" | "MS:1002893" => Some(""),
        _ => None,
    }
}

impl Spectrum {
    /// Intensity of peak `i` as the file wrote it.
    pub fn intensity_f64(&self, i: usize) -> f64 {
        match &self.wide {
            Some(w) => w.get(i).copied().unwrap_or(0.0),
            None => self.intensity.get(i).map_or(0.0, |&x| x as f64),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromKind {
    Tic,
    Bpc,
    Pda,
    /// Pump pressure (MS:1003019, or an id that starts with "Pump Pressure").
    Pressure,
    Srm,
    /// Selected ion current of one SIM ion (MS:1000627); the id is "SIC <m/z>" (or "SIM SIC Q1=<m/z> ..." from msconvert, whose m/z is `q1`).
    Sic,
    /// Any other detector or device trace: it carries no mass-spectrometer term.
    Analog,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chromatogram {
    pub index: usize,
    pub id: String,
    pub kind: ChromKind,
    pub q1: Option<f64>,
    pub q3: Option<f64>,
    /// `unitName` of the intensity array ("" when it has none).
    pub unit: String,
    /// Minutes.
    pub time: Vec<f64>,
    pub intensity: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Spectrum(Spectrum),
    /// The ion mobility of the spectrum that follows, only for a spectrum that has any (an ion mobility array or a scan attribute).
    Mobility(Mobility),
    /// An extra per-peak array (charge, signal-to-noise, a named one) of the spectrum that follows, only when it has as many values as the spectrum has peaks.
    Extra(Extra),
    Chromatogram(Chromatogram),
    /// Name of a cvParam of an `<analyzer>` component (instrumentConfiguration), e.g. "quadrupole", "orbitrap".
    Analyzer(String),
    /// The item just before (or this chromatogram) has damaged data and is delivered with no points, or with its finite points: only a marker, counted
    /// by `parse` into `Losses` (`readers::SPECTRUM_DAMAGED`) and never handed to the caller of `parse` or `read`.
    Damaged {
        chromatogram: bool,
    },
    /// The spectrum just after has an array whose label (32 or 64 bit) disagrees with its bytes, which hold exactly the declared count at the other
    /// width (the 0.99 drafts): it was read at the width the bytes prove. Counted by `parse` into `Losses::rewidth`, never handed to the caller.
    Rewidth,
}

/// The ion mobility of one spectrum: `unit` is `k0` (inverse reduced mobility, V·s/cm²), `ms` (drift time) or `` (an array the CV does not name more precisely).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mobility {
    pub index: usize,
    /// One value per peak, only when the array has as many values as the spectrum has peaks.
    pub values: Option<Vec<f64>>,
    pub unit: &'static str,
    /// The mobility of the whole scan (`MS:1002815` or `MS:1002476`) and its unit.
    pub scan: Option<(f64, &'static str)>,
}

/// One extra per-peak array of a spectrum: `cv` is its accession, `name` the CV name or the name given by the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extra {
    pub index: usize,
    pub cv: String,
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Default)]
pub struct Run {
    pub spectra: Vec<Spectrum>,
    pub chromatograms: Vec<Chromatogram>,
    /// Names of the analyzer components of the instrument (lower case), in file order.
    pub analyzers: Vec<String>,
    /// The spectra the file declares and the spectra read (`parse_counted`).
    pub losses: Losses,
}

/// Reads the whole file into memory.
pub fn read<R: Read>(reader: R) -> Result<Run> {
    let mut run = Run::default();
    let losses = parse_counted(reader, |item| match item {
        Item::Spectrum(s) => run.spectra.push(s),
        Item::Chromatogram(c) => run.chromatograms.push(c),
        Item::Analyzer(n) => run.analyzers.push(n.to_lowercase()),
        Item::Mobility(_) | Item::Extra(_) | Item::Damaged { .. } | Item::Rewidth => {}
    })?;
    run.losses = losses;
    Ok(run)
}

#[derive(Clone, Copy, PartialEq)]
enum ArrayKind {
    Mz,
    Intensity,
    Time,
    /// An ion mobility array; the unit is in `Array.mobility`.
    Mobility,
    /// A charge (`MS:1000516`), signal-to-noise (`MS:1000517`) or named non-standard (`MS:1000786`) array: one value per peak, kept as `Item::Extra`.
    Extra,
    Other,
}

struct Array {
    kind: ArrayKind,
    num: Num,
    zlib: bool,
    /// Minutes per unit of a time array.
    minutes: f64,
    mobility: &'static str,
    /// An `Extra` array: its accession, a tab and its name (the CV name, or the value of `MS:1000786`).
    name: String,
    text: String,
}

/// The attributes of an element as borrowed text (no allocation when the value has no escapes).
fn attrs<'a>(e: &'a BytesStart) -> Vec<(&'a str, Cow<'a, str>)> {
    let mut out = Vec::with_capacity(8);
    for a in e.attributes().with_checks(false).filter_map(|a| a.ok()) {
        let v = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .unwrap_or_default();
        // `Attribute::key` borrows the element's buffer, not the temporary `a`
        let key = local(a.key.into_inner());
        out.push((key, v));
    }
    out
}

fn get<'a>(a: &'a [(&str, Cow<str>)], name: &str) -> Option<&'a str> {
    a.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_ref())
}

fn xml_error(e: impl std::fmt::Display) -> Error {
    Error::new("err.file.xml").with("detail", e)
}

struct Spec {
    index: usize,
    id: String,
    len: usize,
    level: u8,
    /// Minutes.
    rt: f64,
    polarity: i8,
    profile: bool,
    filter: String,
    /// The selected ion (or isolation target) of the immediate precursor.
    precursor: Option<f64>,
    mobility_scan: Option<(f64, &'static str)>,
    arrays: Vec<Array>,
    /// An array head the reader cannot use (`err.file.numpress`, a number type the file does not say): the spectrum has no points.
    unreadable: bool,
}

struct Chrom {
    index: usize,
    id: String,
    len: usize,
    arrays: Vec<Array>,
    unreadable: bool,
    unit: String,
    /// Terms of the chromatogram: they decide its kind like in `mzlab/reader/mzml.py`.
    pda: bool,
    pressure: bool,
    ms_term: bool,
    /// `MS:1001473` (selected reaction monitoring chromatogram).
    srm: bool,
    /// The targets of the precursor and product isolation windows.
    q1: Option<f64>,
    q3: Option<f64>,
}

fn finish_spectrum(s: Spec, inf: &mut Inflate) -> Result<peaks::Decoded> {
    if s.unreadable {
        return Ok(peaks::header_only(s));
    }
    match peaks::decode_peaks(s.arrays.iter().map(Array::arr), s.len, inf) {
        Ok(p) => peaks::assemble(s, p),
        // the spectrum's own bytes do not decode: the header with no points, counted; any other error (memory, cancel) stops the read
        Err(e) if crate::readers::damages_one(&e) => Ok(peaks::header_only(s)),
        Err(e) => Err(e),
    }
}

/// Parses an mzML stream, calling `f` for every spectrum and chromatogram in file order. Spare cores decode the arrays (`help`); the items and their
/// order are the same without them.
pub fn parse<R: Read, F: FnMut(Item)>(reader: R, f: F) -> Result<()> {
    parse_counted(reader, f).map(|_| ())
}

/// `parse` that also says how many spectra the file declares (its `spectrumList` count) and how many were read: fewer read is a cut file
/// (`readers::TRUNCATED`) or a list whose count is wrong (`warn.file.mzmlFewer`), never silent.
pub fn parse_counted<R: Read, F: FnMut(Item)>(reader: R, mut f: F) -> Result<Losses> {
    #[cfg(not(target_family = "wasm"))]
    {
        let lease = crate::spare::lease(help::pool::HELPERS);
        help::pool::parse_helped(reader, &mut f, lease.count())
    }
    #[cfg(target_family = "wasm")]
    help::parse_with(reader, &mut f, &mut help::Plain(Inflate::new()))
}

/// `parse_counted` of one `<spectrum>` already in memory, decoded on the calling thread: starting the helper threads costs more than one spectrum's arrays.
pub fn parse_one(spectrum: &[u8], mut f: impl FnMut(Item)) -> Result<Losses> {
    help::parse_with(spectrum, &mut f, &mut help::Plain(Inflate::new()))
}

/// `parse` with the arrays decoded by another instance through `c` (the browser's helper workers, `help::corriere`): the same items in the same order.
pub fn parse_corriere<R: Read, F: FnMut(Item)>(
    reader: R,
    f: F,
    c: &mut dyn Corriere,
) -> Result<()> {
    parse_corriere_counted(reader, f, c).map(|_| ())
}

/// `parse_corriere` that also says what the read lost (`parse_counted`): the damaged spectra counted by `Losses::damaged`.
pub fn parse_corriere_counted<R: Read, F: FnMut(Item)>(
    reader: R,
    mut f: F,
    c: &mut dyn Corriere,
) -> Result<Losses> {
    help::parse_with(reader, &mut f, &mut help::courier::Sent::new(c))
}

/// A spectrum or chromatogram whose two arrays differ in length: a damaged file, never cut to the shorter.
#[cold]
pub(crate) fn lengths(id: &str, index: usize, a: usize, b: usize) -> Error {
    Error::new("err.file.mzmlLengths")
        .with("scan", name_of(id, index))
        .with("a", a)
        .with("b", b)
}

/// How a damaged item is named: its id, else its 1-based position.
pub(crate) fn name_of(id: &str, index: usize) -> String {
    if id.is_empty() {
        (index + 1).to_string()
    } else {
        id.to_string()
    }
}

/// The tags of the file go to the shared header reader (`spechead`, local names, CDATA as text); each finished header becomes an item. The analyzer
/// names of the instrument are read here.
fn parse_loop<R: Read>(reader: R, f: &mut dyn FnMut(Item), out: &mut dyn Decode) -> Result<Losses> {
    let mut xml = Reader::from_reader(BufReader::with_capacity(1 << 16, reader));
    let mut buf = Vec::new();
    let mut n = Counts::default();
    let mut rd = spechead::Reader::default();
    rd.keep_binary = true;
    let mut levels = build::Levels::default();
    let mut in_analyzer = false;
    // items the lists declare and the items met: a file that declares some and shows none was not understood
    let (mut declared, mut met) = (0usize, 0usize);
    // the spectra the list declares, the spectra whose end was read (optical ones included) and whether the document closes
    let (mut spec_declared, mut closed) = (0usize, false);
    // inside an item (a chromatogram when true) and whether the rest of a broken one is being skipped
    let (mut inside, mut skipping) = (None::<bool>, false);
    loop {
        let at = xml.buffer_position();
        let ev = match xml.read_event_into(&mut buf) {
            // every syntax error of the reader is input that ends inside a markup: a cut file, read up to its last whole item
            Err(quick_xml::Error::Syntax(_)) => break,
            // a broken element: the item goes on as its header with no points, the rest is skipped to the next item; outside an item, refused
            Err(_) if (inside.is_some() || skipping) && xml.buffer_position() > at => {
                if let Some(mut h) = inside.take().and(rd.take()) {
                    h.arrays.clear();
                    finish_item(h, true, &mut n, &mut levels, f, out)?;
                }
                skipping = true;
                // the reader keeps the broken element open: end tags are not matched from here on
                xml.config_mut().check_end_names = false;
                buf.clear();
                continue;
            }
            ev => ev.map_err(xml_error)?,
        };
        match ev {
            Event::Eof => break,
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = local(e.local_name().into_inner());
                let a = attrs(e);
                match name {
                    "analyzer" if !empty => in_analyzer = true,
                    "cvParam" if in_analyzer => {
                        out.item(Item::Analyzer(get(&a, "name").unwrap_or("").to_string()), f)?
                    }
                    "spectrumList" | "chromatogramList" => {
                        let c = list_count(&a);
                        declared += c;
                        spec_declared += c * usize::from(name == "spectrumList");
                    }
                    "spectrum" | "chromatogram" => {
                        met += 1;
                        skipping = false;
                        inside = (!empty).then_some(name == "chromatogram");
                    }
                    _ => {}
                }
                if !skipping {
                    rd.start(name, &a, empty);
                }
            }
            Event::Text(ref t) if rd.in_binary() => {
                // base64 has no entities and decode_array drops white space itself: take the raw text unless it has a reference
                if t.contains('&') {
                    rd.text(&t.xml10_content());
                } else {
                    rd.text(t);
                }
            }
            Event::CData(ref t) if rd.in_binary() => rd.text(&t[..]),
            Event::End(ref e) => {
                let name = local(e.local_name().into_inner());
                match name {
                    "analyzer" => in_analyzer = false,
                    "mzML" => closed = true,
                    _ => {}
                }
                if let Some(h) = rd.end(name).filter(|_| !skipping) {
                    inside = None;
                    finish_item(h, false, &mut n, &mut levels, f, out)?;
                }
            }
            _ => {}
        }
        buf.clear();
    }
    if declared > 0 && met == 0 {
        return Err(Error::new("err.file.mzmlNoItems").with("count", declared));
    }
    let cause = if closed {
        FEWER
    } else {
        crate::readers::TRUNCATED
    };
    Ok(Losses::of(spec_declared, n.read, cause))
}

/// The `count` of a `spectrumList` or `chromatogramList`, 0 when absent or not a number.
fn list_count(a: &[(&str, std::borrow::Cow<str>)]) -> usize {
    get(a, "count")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// The counters of `parse_loop`: spectra delivered, chromatograms delivered, spectra whose end was read (optical ones included).
#[derive(Default)]
struct Counts {
    spec: usize,
    chrom: usize,
    read: usize,
}

/// A finished header becomes its item. `broken`: the item's XML broke, so it goes on as its header with no points (the table counts it, so the engine
/// does too), `damaged`, counted by `parse`.
fn finish_item(
    h: spechead::Head,
    broken: bool,
    n: &mut Counts,
    levels: &mut build::Levels,
    f: &mut dyn FnMut(Item),
    out: &mut dyn Decode,
) -> Result<()> {
    if h.chromatogram {
        let mut c = build::chromatogram(h, n.chrom)?;
        c.unreadable |= broken;
        out.chromatogram(c, f)?;
        n.chrom += 1;
        return Ok(());
    }
    n.read += 1;
    let (id, level) = (h.id.clone(), h.level());
    if let Some(mut s) = build::spectrum(h, n.spec, levels)? {
        s.unreadable |= broken;
        out.spectrum(s, f)?;
        n.spec += 1;
    }
    levels.push(id, level);
    Ok(())
}

/// Cause of a complete file whose `spectrumList` declares more spectra than it holds.
pub const FEWER: &str = "warn.file.mzmlFewer";

/// Minutes per unit of a time cvParam, from its `unitAccession` or `unitName` (either alone is enough): the `RtUnit` rule of the parser, so seconds,
/// milliseconds and hours read the same in every mzML reader of the engine.
pub(crate) fn rt_minutes(unit_name: Option<&str>, unit_acc: Option<&str>) -> f64 {
    let t = spechead::Term {
        unit_acc: unit_acc.unwrap_or("").to_string(),
        unit_name: unit_name.unwrap_or("").to_string(),
        ..Default::default()
    };
    spechead::RtUnit::of(&t).minutes()
}

#[cfg(test)]
#[path = "mzml_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "mzml_draft_tests.rs"]
mod draft_tests;
