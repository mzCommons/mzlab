//! Streaming readers of spectral libraries: MSP (and AMDIS `.msl`), MGF, MassBank records (`.txt`), JSON arrays (MoNA, GNPS) and JSON lines (mzMine).
//! `Parser::push` takes the file in any chunking (even in the middle of a character) and calls the callback for every usable record.
//! A record without a precursor or without peaks is counted and dropped, never an error; text fields are cut at `MAX_FIELD_BYTES`.

use crate::error::{Error, Result};
use crate::spec::{Meta, Spectrum, MAX_FIELD_BYTES, MAX_RAW_PEAKS, PUBLICATION_NOTE};

/// A text line longer than this is skipped (counted as broken); an unbounded line would eat the memory.
const MAX_LINE: usize = 16 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Msp,
    Mgf,
    MassBank,
    Json,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub read: u64,
    pub dropped: u64,
    pub no_prec: u64,
    pub no_peaks: u64,
    pub broken: u64,
    /// spectra kept with only their first `MAX_RAW_PEAKS` peaks (the import summary names them: `lib.cutN`)
    pub cut: u64,
    /// ambiguous single-comma values (`250,123`) read as decimals because nothing in the file decided
    pub comma_ambig: u64,
    /// the file held both unambiguous decimal-comma and thousands-comma numbers
    pub comma_mixed: bool,
    /// spectra whose peak count differed from `Num Peaks` / `PK$NUM_PEAK` (peaks kept)
    pub count_mismatch: u64,
    /// peak segments with a single number and no intensity (cut mid-peak; earlier peaks kept)
    pub half_peak: u64,
    /// spectra whose explicit charge sign contradicted their explicit polarity
    pub charge_conflict: u64,
}

/// Format by extension, otherwise by the first bytes. `lib.err.unsupported`: commercial binary libraries; `lib.err.unknown`: anything else.
pub fn detect(name: &str, head: &[u8]) -> Result<Format> {
    let n = name.to_ascii_lowercase();
    let ext_is = |e: &[&str]| e.iter().any(|x| n.ends_with(x));
    if ext_is(&[".lib", ".mzvault", ".sqlite", ".db", ".nist"]) {
        return Err(Error::new("lib.err.unsupported"));
    }
    if ext_is(&[".msp", ".msl"]) {
        return Ok(Format::Msp);
    }
    if ext_is(&[".mgf"]) {
        return Ok(Format::Mgf);
    }
    if ext_is(&[".json", ".jsonl", ".ndjson"]) {
        return Ok(Format::Json);
    }
    let h = String::from_utf8_lossy(head.get(..8192).unwrap_or(head));
    let first = h.trim_start_matches('\u{feff}').trim_start();
    if h.as_bytes()
        .windows(10)
        .any(|w| w.eq_ignore_ascii_case(b"BEGIN IONS"))
    {
        Ok(Format::Mgf)
    } else if first.starts_with('{') || first.starts_with('[') {
        Ok(Format::Json)
    } else if h
        .lines()
        .any(|l| starts_with_ci(l.trim_start(), "ACCESSION:"))
    {
        Ok(Format::MassBank)
    } else if h.lines().any(|l| {
        let l = l.trim();
        starts_with_ci(l, "name:") || starts_with_ci(l, "name :")
    }) {
        Ok(Format::Msp)
    } else {
        Err(Error::new("lib.err.unknown"))
    }
}

/// `t` starts with `p`, ignoring the case of ASCII letters (`p` is ASCII).
fn starts_with_ci(t: &str, p: &str) -> bool {
    t.as_bytes()
        .get(..p.len())
        .is_some_and(|h| h.eq_ignore_ascii_case(p.as_bytes()))
}

// ---------------------------------------------------------------- one record

/// Normalised key: lower case without spaces, underscores and hyphens.
fn key_of(k: &str) -> String {
    k.chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn limit(s: &str) -> String {
    let t = s.trim();
    if t.len() <= MAX_FIELD_BYTES {
        return t.to_string();
    }
    let mut e = MAX_FIELD_BYTES;
    while !t.is_char_boundary(e) {
        e -= 1;
    }
    t[..e].to_string()
}

mod ident;
mod json;
mod lines;
mod num;
pub(crate) mod one;
mod pol;
mod rec;
mod scan;
mod text;
use num::{
    comma_peak_pair, decimal_comma, find_number_c, next_number, parse_float_noted,
    parse_float_with, scan_range, CommaEvidence, CommaMode,
};
pub(crate) use rec::is_placeholder;
use rec::{finish, norm_key, Rec, K};
use scan::{scan_comma_evidence, CommaScanner};

// ---------------------------------------------------------------- the parser

pub struct Parser<F: FnMut(Spectrum)> {
    fmt: Format,
    cb: F,
    pub stats: Stats,
    ev: CommaEvidence,
    scanner: Option<CommaScanner>,
    forced_mode: Option<CommaMode>,
    line: Vec<u8>,
    skipping: bool,
    cur: Option<Rec>,
    /// The record of the last spectrum, emptied, for the next one.
    spare: Option<Rec>,
    in_peaks: bool,
    // JSON splitting
    depth: u32,
    in_str: bool,
    esc: bool,
    obj: Vec<u8>,
    obj_skip: bool,
}

impl<F: FnMut(Spectrum)> Parser<F> {
    pub fn new(fmt: Format, cb: F) -> Self {
        Parser {
            fmt,
            cb,
            stats: Stats::default(),
            ev: CommaEvidence::default(),
            scanner: None,
            forced_mode: None,
            line: Vec::new(),
            skipping: false,
            cur: None,
            spare: None,
            in_peaks: false,
            depth: 0,
            in_str: false,
            esc: false,
            obj: Vec::new(),
            obj_skip: false,
        }
    }

    pub fn format(&self) -> Format {
        self.fmt
    }

    /// Feeds bytes to the optional file-wide comma pre-scan before the first `push`.
    pub fn scan_chunk(&mut self, data: &[u8]) {
        self.scanner
            .get_or_insert_with(|| CommaScanner::new(self.fmt))
            .push(data);
    }

    /// Locks file-wide comma interpretation from `scan_chunk` calls before `push`.
    pub fn finish_scan(&mut self) {
        if let Some(sc) = self.scanner.take() {
            let ev = sc.finish();
            self.forced_mode = Some(ev.resolve());
            self.stats.comma_mixed = ev.saw_dec && ev.saw_thou;
            self.ev = ev;
        }
    }

    /// The first ambiguous single-comma value (`250,123`) seen when nothing in the file decided.
    pub fn first_comma_ambig(&self) -> Option<&str> {
        self.ev.first_ambig.as_deref()
    }

    fn comma_mode(&self) -> CommaMode {
        self.forced_mode.unwrap_or_else(|| self.ev.resolve())
    }

    pub fn push(&mut self, data: &[u8]) {
        if self.fmt == Format::Json {
            self.push_json(data);
            return;
        }
        let mut start = 0;
        for (i, &b) in data.iter().enumerate() {
            if b == b'\n' {
                if self.skipping {
                    self.skipping = false;
                } else if self.line.is_empty() {
                    let part = data.get(start..i).unwrap_or_default();
                    if part.len() > MAX_LINE {
                        self.stats.broken += 1;
                    } else {
                        self.dispatch_line(part);
                    }
                } else {
                    self.add_line_bytes(data.get(start..i).unwrap_or_default());
                    self.end_line();
                }
                start = i + 1;
            }
        }
        self.add_line_bytes(data.get(start..).unwrap_or_default());
    }

    fn add_line_bytes(&mut self, part: &[u8]) {
        if self.skipping {
            return;
        }
        if self.line.len() + part.len() > MAX_LINE {
            self.skipping = true;
            self.line.clear();
            self.stats.broken += 1;
            return;
        }
        self.line.extend_from_slice(part);
    }

    fn dispatch_line(&mut self, bytes: &[u8]) {
        let s = text::decode_line(bytes);
        let s = s.strip_suffix('\r').unwrap_or(&s);
        let s = s.trim_start_matches('\u{feff}');
        match self.fmt {
            Format::Msp => self.msp(s),
            Format::Mgf => self.mgf(s),
            Format::MassBank => self.massbank(s),
            Format::Json => {}
        }
    }

    fn end_line(&mut self) {
        if self.skipping {
            self.skipping = false;
            return;
        }
        let bytes = std::mem::take(&mut self.line);
        self.dispatch_line(&bytes);
        self.line = bytes;
        self.line.clear();
    }

    pub fn end(&mut self) {
        if self.fmt == Format::Json {
            if self.depth > 0 || !self.obj.is_empty() {
                self.stats.dropped += 1;
                self.stats.broken += 1;
                self.obj.clear();
                self.depth = 0;
            }
            return;
        }
        // an MGF block with no `END IONS` and no line end: the last number may be cut short
        let cut = self.fmt == Format::Mgf
            && self.cur.is_some()
            && !self.line.trim_ascii().eq_ignore_ascii_case(b"END IONS");
        if cut {
            self.line.clear();
        }
        if !self.line.is_empty() && !self.skipping {
            self.end_line();
        }
        if self.cur.is_some() {
            if self.fmt == Format::Mgf {
                self.stats.broken += 1;
            }
            self.emit();
        }
    }

    fn drop_broken(&mut self) {
        self.stats.dropped += 1;
        self.stats.broken += 1;
        self.cur = None;
        self.in_peaks = false;
    }

    fn emit(&mut self) {
        self.in_peaks = false;
        let mode = self.comma_mode();
        if let Some(mut c) = self.cur.take() {
            let s = finish(
                &mut c,
                &mut self.stats,
                self.fmt == Format::Msp,
                mode,
                &mut self.ev,
            );
            c.reset();
            self.spare = Some(c);
            if let Some(s) = s {
                (self.cb)(s);
            }
        }
    }

    fn new_rec(&mut self) -> Rec {
        self.spare.take().unwrap_or_default()
    }
}

/// Reads a whole text in memory (tests, small files): all the spectra and the statistics.
/// Pre-scans comma usage across numeric fields and peak lines so record 1 sees later evidence.
pub fn parse_all(fmt: Format, data: &[u8]) -> (Vec<Spectrum>, Stats) {
    let ev = scan_comma_evidence(fmt, data);
    let mode = ev.resolve();
    let mut out = Vec::new();
    let mut p = Parser::new(fmt, |s| out.push(s));
    p.forced_mode = Some(mode);
    p.stats.comma_mixed = ev.saw_dec && ev.saw_thou;
    p.ev = ev;
    p.push(data);
    p.end();
    let st = p.stats;
    (out, st)
}

/// Concise warning messages for parser anomalies in `st`.
pub fn warnings_of(st: &Stats, first_ambig: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    if st.comma_mixed {
        out.push(
            "mixed decimal-comma and thousands-comma numbers found; clear values parsed by their own form"
                .to_string(),
        );
    } else if st.comma_ambig > 0 {
        let sample = first_ambig.unwrap_or("?");
        out.push(format!(
            "{} ambiguous single-comma number(s) read as decimal (first: {sample})",
            st.comma_ambig
        ));
    }
    if st.charge_conflict > 0 {
        out.push(format!(
            "{} record(s) with contradictory polarity and charge sign",
            st.charge_conflict
        ));
    }
    if st.count_mismatch > 0 {
        out.push(format!(
            "{} record(s) with peak count differing from declared count (peaks kept)",
            st.count_mismatch
        ));
    }
    if st.half_peak > 0 {
        out.push(format!(
            "{} peak line(s) cut mid-peak without intensity",
            st.half_peak
        ));
    }
    if st.broken > 0 {
        out.push(format!(
            "{} incomplete or broken record(s) encountered",
            st.broken
        ));
    }
    out
}

/// Parses a whole text library and returns any human-readable warning lines (used by CLI stderr).
pub fn parse_warnings(fmt: Format, data: &[u8]) -> Vec<String> {
    let ev = scan_comma_evidence(fmt, data);
    let mode = ev.resolve();
    let mut p = Parser::new(fmt, |_| {});
    p.forced_mode = Some(mode);
    p.stats.comma_mixed = ev.saw_dec && ev.saw_thou;
    p.ev = ev;
    p.push(data);
    p.end();
    warnings_of(&p.stats, p.first_comma_ambig())
}
