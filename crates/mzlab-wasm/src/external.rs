//! A reader that lives in a readers module (`wasm-lettori/<family>/`, docs/agenti/readers-module.md) and not in the engine: `ExternalReader` is a `Lettore` over the synchronous
//! functions of the session interface of the module, which the page loads in the same worker (`rust-nativo.js`). The conversion of the answers (JSON, typed arrays) into the types of
//! the contract is in `Replies` and does not touch JS, so it is tried natively with a fake `Module`; `JsModule` is the one that calls the functions. The index and the scans cross as
//! one byte array each (`mzlab_core::transport`), the rest as JSON.
use std::cell::RefCell;
use std::collections::{hash_map::Entry, HashMap, HashSet};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlsrm::ChromTerms;
use mzlab_core::mzmlwrite::{Header, SpectrumExtra};
use mzlab_core::readers::{
    cause_key, ChromatogramEntry, Field, Format, Losses, Reader, Sample, ScanEntry,
    BRUKER_RECALIBRATION, CHECKSUM, EVENTS_REFUSED, HEADER_REBUILT, MEMBER_MISSING, RAW_DAMAGED,
    SPECTRUM_DAMAGED, TRUNCATED,
};
use mzlab_core::readers::{
    AGILENT_MASS_CAL, CUT_END, CUT_UNKNOWN, DETECTOR_LOST, NO_INDEX, SETTINGS_CUT, START_DAMAGED,
    TEXT_COPY, TRACES_ONLY, TRAILER_LOST, WIFF_NO_MASSES,
};
use mzlab_core::transport::{decode_dad, decode_extra, decode_index, decode_scansione, PROTOCOLLO};

/// The session interface of a module, as the engine uses it: JSON texts, and the index and the scans as bytes. An error is the `Error` of the module (same key).
pub trait Module {
    /// The version of the transport the module speaks (`transport::PROTOCOLLO`).
    fn protocol(&mut self) -> Result<u32>;
    fn samples(&mut self) -> Result<String>;
    /// The index of sample `c` (`transport::encode_index`).
    fn index(&mut self, c: usize) -> Result<Vec<u8>>;
    /// `index` less the TIC of the product scans (`Reader::index_rows`); a module without it answers the whole index.
    fn index_rows(&mut self, c: usize) -> Result<Vec<u8>> {
        self.index(c)
    }
    /// Scan `k` of sample `c` (`transport::encode_scansione`).
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>>;
    /// Scan `k` of sample `c` decoded: from the block of `scan`, unless the module hands its columns over apart (`JsModule`).
    fn scan_spectrum(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        decode_scansione(k, &self.scan(c, k)?)
    }
    /// What the mzML says of scan `k` of sample `c` besides its points (`transport::encode_extra`).
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>>;
    /// `scan_extra` less what no row of the index reads (`Reader::row_extra`: a Thermo `.raw` leaves out its trailer userParams); a module of an older
    /// build has none and answers the whole of it.
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        self.scan_extra(c, k)
    }
    /// The profile points of scan `k` kept apart from its peaks (`Reader::scan_profile`, `transport::encode_scan`); `None`: the scan has none, or the
    /// module (an older build) has no such function.
    fn scan_profile(&mut self, _c: usize, _k: usize) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String>;
    fn chromatograms(&mut self, c: usize) -> Result<String>;
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String>;
    fn method(&mut self, c: usize) -> Result<String>;
    fn file_header(&mut self, c: usize) -> Result<String>;
    /// The spectra a truncated file declares but does not hold (a module of an older build knows none: 0).
    fn missing(&mut self, _c: usize) -> Result<u32> {
        Ok(0)
    }
    /// The scans the file declares (`Losses::declared`): with `missing` and the rows of the index it says whether the missing ones have a row. `None`: a
    /// module of an older build, whose cause alone decides.
    fn declared(&mut self, _c: usize) -> Result<Option<u32>> {
        Ok(None)
    }
    /// The key of why scans are `missing` (`Losses::cause`; a module of an older build says none: the file is cut).
    fn cause(&mut self, _c: usize) -> Result<String> {
        Ok(String::new())
    }
    /// The optical (DAD / PDA) answers of sample `c`, JSON as `Reader::dad_*` gives them; `None`: the sample has no optical matrix, or the module (an older build, or a family
    /// without a detector) has no such function. The routes of the UV map, spectrum, trace and band ask the module, which holds the matrix.
    fn dad_map(&mut self, _c: usize) -> Result<Option<String>> {
        Ok(None)
    }
    fn dad_spectrum(&mut self, _c: usize, _rt0: f64, _rt1: f64) -> Result<Option<String>> {
        Ok(None)
    }
    fn dad_wavelength(&mut self, _c: usize, _nm0: f64, _nm1: f64) -> Result<Option<String>> {
        Ok(None)
    }
    fn dad_propose(&mut self, _c: usize, _rt0: f64, _rt1: f64) -> Result<Option<String>> {
        Ok(None)
    }
    /// The whole matrix (`transport::encode_dad`), for the routes that combine two (`/api/pdasub`).
    fn dad_data(&mut self, _c: usize) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// An answer of the module the engine cannot decode (`err.module.reply`, as `transport` says it).
fn broken(what: &str) -> Error {
    Error::new("err.module.reply").with("detail", what)
}

thread_local! { static NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new()); }

/// The text as a `&'static str` (the keys and the names of the parameters of `Error` are static): each distinct text is kept once.
fn interned(s: &str) -> &'static str {
    NAMES.with(|n| {
        let mut n = n.borrow_mut();
        if let Some(&k) = n.get(s) {
            return k;
        }
        let k: &'static str = Box::leak(s.to_string().into_boxed_str());
        n.insert(k);
        k
    })
}

/// The `Error` a module threw: `{"error_key": ..., "params": {...}}`; anything else is an unreadable answer.
pub(crate) fn module_error(e: &str) -> Error {
    let Ok(v) = json::parse(e.as_bytes()) else {
        return broken("module");
    };
    let Some(key) = v.get("error_key").and_then(Value::str) else {
        return broken("module");
    };
    let mut err = Error::new(interned(key));
    if let Some(Value::Obj(p)) = v.get("params") {
        for (k, x) in p {
            err = err.with(interned(k), x.str().unwrap_or_default());
        }
    }
    err
}

fn doc(t: &str) -> Result<Value> {
    json::parse(t.as_bytes())
}

fn text(v: Option<&Value>) -> String {
    v.and_then(Value::str).unwrap_or_default().to_string()
}

fn pairs(v: Option<&Value>) -> Vec<(String, String)> {
    v.map(Value::arr)
        .unwrap_or_default()
        .iter()
        .map(|p| (text(p.at(0)), text(p.at(1))))
        .collect()
}

fn format(id: &str) -> Format {
    match id {
        "thermo-raw" => Format::ThermoRaw,
        "sciex-wiff" => Format::SciexWiff,
        "sciex-dam" => Format::SciexDam,
        "agilent-d" => Format::AgilentD,
        "mzml" => Format::Mzml,
        _ => Format::Altro(interned(id)),
    }
}

fn kind_of(name: &str) -> ChromKind {
    match name {
        "Tic" => ChromKind::Tic,
        "Bpc" => ChromKind::Bpc,
        "Pda" => ChromKind::Pda,
        "Pressure" => ChromKind::Pressure,
        "Srm" => ChromKind::Srm,
        "Sic" => ChromKind::Sic,
        "Analog" => ChromKind::Analog,
        _ => ChromKind::Other,
    }
}

fn number(v: Option<&Value>) -> f64 {
    v.and_then(Value::f64).unwrap_or(f64::NAN)
}

fn optional(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::f64)
}

fn numbers(v: Option<&Value>) -> Vec<f64> {
    v.map(Value::arr)
        .unwrap_or_default()
        .iter()
        .map(|x| x.f64().unwrap_or(f64::NAN))
        .collect()
}

/// The conversions of the answers of a module into the types of the contract.
pub(crate) struct Replies;

impl Replies {
    /// `{formato, campioni:[{id,name,scans}]}`.
    pub(crate) fn samples(t: &str) -> Result<(Format, Vec<Sample>)> {
        let v = doc(t)?;
        let c = v
            .get("campioni")
            .map(Value::arr)
            .unwrap_or_default()
            .iter()
            .map(|c| Sample {
                id: number(c.get("id")) as u32,
                name: text(c.get("name")),
                scansioni: number(c.get("scans")) as usize,
                size: c.get("size").and_then(Value::f64).map(|d| d as u64),
            })
            .collect::<Vec<_>>();
        if c.is_empty() {
            return Err(broken("samples"));
        }
        Ok((format(&text(v.get("formato"))), c))
    }

    /// `not_carried:[[field,reason]]` of the samples answer (`Reader::not_carried` of the module's reader), each text kept once.
    pub(crate) fn not_carried(t: &str) -> Result<&'static [(&'static str, &'static str)]> {
        let v: Vec<_> = pairs(doc(t)?.get("not_carried"))
            .iter()
            .map(|(f, r)| (interned(f), interned(r)))
            .collect();
        Ok(Box::leak(v.into_boxed_slice()))
    }

    /// The index as the module wrote it (`transport::decode_index`).
    pub(crate) fn index(b: &[u8]) -> Result<Vec<ScanEntry>> {
        decode_index(b)
    }
}

/// The answers about the scans and their headers.
pub struct ScanReplies;

impl ScanReplies {
    /// The scan as the module sends it, with the id and the filter of its row of the index.
    pub(crate) fn scan(mut s: Spectrum, row: Option<&ScanEntry>) -> Spectrum {
        if let Some(r) = row {
            s.id = r.id.clone();
            s.filter = r.filtro.clone();
        }
        s
    }

    /// `[{name, value, unit, cv}]`.
    pub(crate) fn scan_header(t: &str) -> Result<Vec<Field>> {
        let opt = |v: Option<&Value>| v.and_then(Value::str).map(str::to_string);
        Ok(doc(t)?
            .arr()
            .iter()
            .map(|f| Field {
                name: text(f.get("name")),
                valore: text(f.get("value")),
                unita: opt(f.get("unit")),
                cv: opt(f.get("cv")),
            })
            .collect())
    }

    /// `[{id, kind, unit}]`, with `terms` where the file has some (`kind` is the name of the `ChromKind`).
    pub(crate) fn chromatograms(t: &str) -> Result<Vec<ChromatogramEntry>> {
        Ok(doc(t)?
            .arr()
            .iter()
            .map(|x| ChromatogramEntry {
                id: text(x.get("id")),
                tipo: kind_of(&text(x.get("kind"))),
                unita: text(x.get("unit")),
                terms: ChromTerms::from_json(x.get("terms")),
            })
            .collect())
    }
}

/// The answers about the chromatograms and the header of the mzML.
pub struct TraceReplies;

impl TraceReplies {
    /// `{id, kind, q1, q3, unit, time, intensity}`.
    pub(crate) fn chromatogram(t: &str) -> Result<Chromatogram> {
        let x = doc(t)?;
        Ok(Chromatogram {
            index: 0,
            id: text(x.get("id")),
            kind: kind_of(&text(x.get("kind"))),
            q1: optional(x.get("q1")),
            q3: optional(x.get("q3")),
            unit: text(x.get("unit")),
            time: numbers(x.get("time")),
            intensity: numbers(x.get("intensity")),
        })
    }

    /// The header of the mzML (`null`: the reader has none); the fields are those of `Sessions::file_header` of the module.
    pub(crate) fn file_header(t: &str) -> Result<Option<Header>> {
        let v = doc(t)?;
        if v.is_null() {
            return Ok(None);
        }
        let pair = |k: &str| {
            v.get(k)
                .filter(|p| !p.is_null())
                .map(|p| (text(p.at(0)), text(p.at(1))))
        };
        let strs = |k: &str| {
            v.get(k)
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|s| s.str().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
        };
        let opt = |k: &str| v.get(k).and_then(Value::str).map(str::to_string);
        Ok(Some(Header {
            run: text(v.get("run")),
            sources: strs("sources"),
            instrument: pair("instrument"),
            components: v
                .get("components")
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|c| (text(c.at(0)), text(c.at(1)), text(c.at(2))))
                .collect(),
            configs: v
                .get("configs")
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|l| {
                    l.arr()
                        .iter()
                        .map(|c| (text(c.at(0)), text(c.at(1)), text(c.at(2))))
                        .collect()
                })
                .collect(),
            software: pair("software").unwrap_or_default(),
            acquired: opt("acquired"),
            serial: opt("serial"),
            source_sha1: strs("source_sha1"),
            source_cv: pairs(v.get("source_cv")),
            sample: pair("sample"),
            run_params: pairs(v.get("run_params")),
            content: pairs(v.get("content")),
            extra_software: v
                .get("extra_software")
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|c| (text(c.at(0)), text(c.at(1)), text(c.at(2))))
                .collect(),
            no_ms1: v.get("no_ms1").and_then(Value::bool).unwrap_or(false),
            centroided: v.get("centroided").and_then(Value::bool).unwrap_or(false),
            ..Header::default()
        }))
    }
}

/// A `Lettore` over a `Module`.
pub struct ExternalReader<M: Module> {
    m: M,
    format: Format,
    samples: Vec<Sample>,
    not_carried: &'static [(&'static str, &'static str)],
    indexes: HashMap<usize, Vec<ScanEntry>>,
    rows: HashMap<usize, Vec<ScanEntry>>, // asked before the scans are decoded, without the TIC of the product scans
}

impl<M: Module> ExternalReader<M> {
    pub fn new(mut m: M) -> Result<Self> {
        // a module cached from another version of the site speaks another transport: the page asks to load it again
        if m.protocol()? != PROTOCOLLO {
            return Err(Error::new("err.file.wiffLoad")
                .with("family", "thermo")
                .with("detail", "protocol"));
        }
        let answer = m.samples()?;
        let (format, samples) = Replies::samples(&answer)?;
        Ok(ExternalReader {
            m,
            format,
            samples,
            not_carried: Replies::not_carried(&answer)?,
            indexes: HashMap::new(),
            rows: HashMap::new(),
        })
    }
}

impl<M: Module> ExternalReader<M> {
    /// The scan with the id and the filter of its row of the index; the filter of an Agilent SIM scan also names its ions, as its linked reader writes it.
    fn named(&mut self, c: usize, k: usize, s: Spectrum) -> Result<Spectrum> {
        let mut s = ScanReplies::scan(s, self.index_rows(c)?.get(k));
        if self.format == Format::AgilentD {
            s.filter = mzlab_core::readers::filter_with_ions(&s.filter, &s.mz);
        }
        Ok(s)
    }
}

impl<M: Module> Reader for ExternalReader<M> {
    fn format(&self) -> Format {
        self.format
    }
    fn samples(&self) -> &[Sample] {
        &self.samples
    }
    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        if !self.indexes.contains_key(&c) {
            let r = Replies::index(&self.m.index(c)?)?;
            self.indexes.insert(c, r);
        }
        Ok(self.indexes.get(&c).map_or(&[][..], Vec::as_slice))
    }
    /// A timsTOF module decodes every MS2 frame for the TIC of `index`: its rows alone are asked until someone reads that column.
    fn index_rows(&mut self, c: usize) -> Result<&[ScanEntry]> {
        let sums = matches!(self.format, Format::Altro("bruker-tdf" | "bruker-tsf"));
        if !sums || self.indexes.contains_key(&c) {
            return self.index(c);
        }
        if let Entry::Vacant(v) = self.rows.entry(c) {
            v.insert(Replies::index(&self.m.index_rows(c)?)?);
        }
        Ok(self.rows.get(&c).map_or(&[][..], Vec::as_slice))
    }
    #[rustfmt::skip]    fn index_without_tic(&mut self, c: usize) -> Result<&[ScanEntry]> { self.index_rows(c) }
    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        let s = self.m.scan_spectrum(c, k)?;
        self.named(c, k, s)
    }
    fn scan_profile(&mut self, c: usize, k: usize) -> Result<Option<Spectrum>> {
        let Some(b) = self.m.scan_profile(c, k)? else {
            return Ok(None);
        };
        self.named(c, k, decode_scansione(k, &b)?).map(Some)
    }
    /// The extras the reader of the module gives for its scan `k` (precursors, activation, isolation window, the maker's totals): the header and the
    /// row of the index are then the ones of the app and the CLI. An answer that does not decode leaves the plain precursor, as a scan that cannot be read.
    fn scan_extra(&mut self, c: usize, k: usize, _s: &Spectrum) -> SpectrumExtra {
        let e = self.m.scan_extra(c, k).and_then(|b| decode_extra(&b));
        e.unwrap_or_default()
    }
    /// The extras a row of the index reads, without the userParams the module would otherwise encode, send and the engine decode for every scan.
    fn row_extra(&mut self, c: usize, k: usize, s: &Spectrum) -> SpectrumExtra {
        // Retry the full trailer only when the compact reply failed or was truncated.
        self.m
            .row_extra(c, k)
            .and_then(|b| decode_extra(&b))
            .unwrap_or_else(|_| self.scan_extra(c, k, s))
    }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        ScanReplies::scan_header(&self.m.scan_header(c, k)?)
    }
    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        ScanReplies::chromatograms(&self.m.chromatograms(c)?)
    }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        TraceReplies::chromatogram(&self.m.chromatogram(c, id)?)
    }
    fn method(&mut self, c: usize) -> Result<String> {
        self.m.method(c)
    }
    fn missing(&mut self, c: usize) -> usize {
        self.m.missing(c).unwrap_or(0) as usize
    }
    /// As the module's reader. The scans not read have a row of the index with no points, or no row at all: the module says how many scans the file
    /// declares, so both count the same; without that number (an older module) the cause decides.
    fn losses(&mut self, c: usize) -> Result<Losses> {
        // the index first: reading it can find more damage
        let n = self.index(c)?.len();
        let lacking = self.missing(c);
        // a sample with no scan (MRM) declares cycles, not rows
        let declared = self.m.declared(c)?.map(|d| d as usize);
        let declared = declared.filter(|&d| d > 0 && d >= n);
        let of = |old: usize, cause| {
            let d = declared.unwrap_or(old);
            let l = Losses::of(d, d.saturating_sub(lacking), cause);
            match n == 0 && declared.is_some() {
                true => l.in_cycles(),
                false => l,
            }
        };
        Ok(match self.m.cause(c)?.as_str() {
            EVENTS_REFUSED => Losses::of(n, n.saturating_sub(lacking), EVENTS_REFUSED),
            RAW_DAMAGED => Losses::of(n, n.saturating_sub(lacking), RAW_DAMAGED),
            HEADER_REBUILT => Losses::complete(n).with_rebuilt_header(true),
            TEXT_COPY => Losses::complete(n).with_text_copy(true),
            DETECTOR_LOST => Losses::complete(n).with_detectors(lacking),
            BRUKER_RECALIBRATION => Losses::complete(n).with_lost_recalibration(true),
            AGILENT_MASS_CAL => Losses::complete(n).with_other_mz(AGILENT_MASS_CAL),
            Losses::WATERS_NO_CALIBRATION => {
                of(n + lacking, Losses::WATERS_NO_CALIBRATION).with_no_calibration(true)
            }
            SETTINGS_CUT => Losses::complete(n).with_settings_cut(true),
            START_DAMAGED => Losses::complete(n).with_start_damaged(true),
            CUT_UNKNOWN => of(n, CUT_UNKNOWN).with_cut_unknown(true),
            TRAILER_LOST => Losses::complete(n).with_other_mz(TRAILER_LOST),
            NO_INDEX => Losses::complete(n).with_other_mz(NO_INDEX),
            SPECTRUM_DAMAGED => of(n, SPECTRUM_DAMAGED),
            // A trace-only file can end early without losing any indexed spectra.
            TRUNCATED if lacking == 0 => Losses::complete(n).with_cut_end(true),
            TRACES_ONLY => Losses::complete(n).with_traces(lacking),
            CUT_END => Losses::complete(n).with_cut_end(true),
            WIFF_NO_MASSES => Losses::complete(n).with_unnamed(lacking),
            // the module counts the members (`read_report`); the cause is what crosses, so the read stays partial here too
            CHECKSUM => Losses::of(n + lacking, n, CHECKSUM).with_members(1, CHECKSUM),
            MEMBER_MISSING if lacking == 0 => Losses::complete(n).with_members(1, MEMBER_MISSING),
            k => of(n + lacking, cause_key(k).unwrap_or(TRUNCATED)),
        })
    }
    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        self.not_carried
    }
    fn dad_map(&mut self, c: usize) -> Result<Option<String>> {
        self.m.dad_map(c)
    }
    fn dad_spectrum(&mut self, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.m.dad_spectrum(c, rt0, rt1)
    }
    fn dad_wavelength(&mut self, c: usize, nm0: f64, nm1: f64) -> Result<Option<String>> {
        self.m.dad_wavelength(c, nm0, nm1)
    }
    fn dad_propose(&mut self, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.m.dad_propose(c, rt0, rt1)
    }
    fn dad_data(&mut self, c: usize) -> Result<Option<mzlab_core::wiff::dad::DadData>> {
        self.m.dad_data(c)?.map(|b| decode_dad(&b)).transpose()
    }
    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        TraceReplies::file_header(&self.m.file_header(c)?)
    }
}

mod js;
pub(crate) use js::JsModule;

#[cfg(test)]
#[path = "external_tests.rs"]
mod tests;
