//! Streaming readers of spectral libraries: MSP (and AMDIS `.msl`), MGF, MassBank records (`.txt`), JSON arrays (MoNA, GNPS) and JSON lines (mzMine).
//! `Parser::push` takes the file in any chunking (even in the middle of a character) and calls the callback for every usable record.
//! A record without a precursor or without peaks is counted and dropped, never an error; text fields are cut at `MAX_FIELD_BYTES`.

use crate::error::{Error, Result};
use crate::spec::{Meta, Spectrum, MAX_FIELD_BYTES, MAX_RAW_PEAKS, PUBLICATION_NOTE};
use serde_json::Value;

/// The lines of a MassBank record that hold one value.
const MASSBANK: [(&str, K); 12] = [
    ("ACCESSION", K::Accession),
    ("RECORD_TITLE", K::RecordTitle),
    ("CH$NAME", K::ChName),
    ("CH$FORMULA", K::Formula),
    ("CH$SMILES", K::Smiles),
    ("CH$IUPAC", K::Inchi),
    ("AC$INSTRUMENT", K::Instrument),
    ("AC$INSTRUMENT_TYPE", K::InstrumentType),
    ("LICENSE", K::License),
    ("AUTHORS", K::Authors),
    ("COPYRIGHT", K::Copyright),
    ("PUBLICATION", K::Publication),
];
/// The «SUBKEY value» lines of a MassBank record. `ION_TYPE` is the older name of `PRECURSOR_TYPE`, which is read first.
const MASSBANK_SUB: [(&str, &str, K); 13] = [
    ("CH$LINK", "INCHIKEY", K::InchiKey),
    ("AC$CHROMATOGRAPHY", "RETENTION_TIME", K::RetentionTime),
    ("AC$CHROMATOGRAPHY", "KOVATS_RTI", K::KovatsRi),
    ("AC$CHROMATOGRAPHY", "KOVATS_RI", K::KovatsRi),
    ("AC$CHROMATOGRAPHY", "RETENTION_INDEX", K::RetentionIndex),
    ("AC$CHROMATOGRAPHY", "COLUMN_NAME", K::ColumnName),
    ("AC$MASS_SPECTROMETRY", "ION_MODE", K::IonMode),
    ("AC$MASS_SPECTROMETRY", "IONIZATION", K::Ionization),
    (
        "AC$MASS_SPECTROMETRY",
        "COLLISION_ENERGY",
        K::CollisionEnergy,
    ),
    ("AC$MASS_SPECTROMETRY", "MS_TYPE", K::SpectrumType),
    ("MS$FOCUSED_ION", "PRECURSOR_M/Z", K::PrecursorMz),
    ("MS$FOCUSED_ION", "PRECURSOR_TYPE", K::PrecursorType),
    ("MS$FOCUSED_ION", "ION_TYPE", K::Adduct),
];

/// A text line longer than this is skipped (counted as broken); an unbounded line would eat the memory.
const MAX_LINE: usize = 16 << 20;
/// A JSON object larger than this is skipped (counted as broken).
const MAX_OBJECT: usize = 32 << 20;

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
mod num;
mod pol;
mod rec;
mod scan;
mod text;
use num::{
    comma_peak_pair, decimal_comma, find_number_c, next_number, parse_float_noted,
    parse_float_with, CommaEvidence, CommaMode,
};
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
                self.add_line_bytes(data.get(start..i).unwrap_or_default());
                self.end_line();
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

    fn end_line(&mut self) {
        if self.skipping {
            self.skipping = false;
            return;
        }
        let bytes = std::mem::take(&mut self.line);
        let s = text::decode_line(&bytes);
        let s = s.strip_suffix('\r').unwrap_or(&s);
        let s = s.trim_start_matches('\u{feff}');
        match self.fmt {
            Format::Msp => self.msp(s),
            Format::Mgf => self.mgf(s),
            Format::MassBank => self.massbank(s),
            Format::Json => {}
        }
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

    // ------------------------------------------------ MSP
    fn msp(&mut self, l: &str) {
        let t = l.trim();
        if t.is_empty() {
            if self.cur.is_some() {
                self.emit();
            }
            return;
        }
        if let Some((k, v)) = split_key(t, ':') {
            let mut kb = [0u8; 32];
            let key = norm_key(k, &mut kb);
            // the peaks start with a number: a key after them («Comment: …») is a field too, never a peak
            if !self.in_peaks || key == "name" || !starts_number(t) {
                // a «Name:» line always starts a new record, even without the blank line
                if self.cur.is_some()
                    && key == "name"
                    && (self.in_peaks || self.cur.as_ref().is_some_and(|c| c.has(K::Name)))
                {
                    self.emit();
                }
                if self.cur.is_none() {
                    self.cur = Some(self.new_rec());
                }
                if key == "numpeaks" {
                    self.in_peaks = true;
                    if let Some(c) = self.cur.as_mut() {
                        c.stated = v.trim().parse().unwrap_or(0);
                    }
                    return;
                }
                if let Some(c) = self.cur.as_mut() {
                    c.field_str(key, v.trim());
                }
                return;
            }
        }
        // a line of words is no peak, whatever numbers it holds
        if t.starts_with(char::is_alphabetic) {
            return;
        }
        if self.cur.is_none() {
            if !starts_number(t) {
                return;
            }
            self.cur = Some(self.new_rec());
        }
        self.in_peaks = true;
        let mode = self.comma_mode();
        if let Some(c) = self.cur.as_mut() {
            c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
        }
    }

    // ------------------------------------------------ MGF
    fn mgf(&mut self, l: &str) {
        let t = l.trim();
        if t.is_empty() {
            return;
        }
        if starts_with_ci(t, "BEGIN IONS") {
            if self.cur.is_some() {
                self.drop_broken();
            }
            self.cur = Some(self.new_rec());
            self.in_peaks = false;
            return;
        }
        if starts_with_ci(t, "END IONS") {
            if self.cur.is_some() {
                self.emit();
            } else {
                // A closing marker without the opening one is a broken record, not a global setting.
                self.drop_broken();
            }
            return;
        }
        let mode = self.comma_mode();
        let Some(c) = self.cur.as_mut() else { return };
        if !starts_number(t)
            && let Some((k, v)) = split_key(t, '=')
        {
            let mut kb = [0u8; 32];
            let key = norm_key(k, &mut kb);
            if key == "pepmass" {
                // the first token only (the second is the intensity of the precursor)
                let vt = v.trim();
                let first = vt.split_whitespace().next().unwrap_or(vt);
                // «PEPMASS=0.0» states nothing: PRECURSOR_MZ may
                let (p, ambig) = parse_float_with(first, mode);
                if ambig {
                    self.ev.note_token(first);
                }
                if p.is_finite() && p != 0.0 {
                    c.field(K::PrecursorMz, first);
                }
            } else {
                c.field_str(key, v.trim());
            }
            return;
        }
        if t.starts_with(char::is_alphabetic) {
            return;
        }
        self.in_peaks = true;
        c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
    }

    // ------------------------------------------------ MassBank record
    fn massbank(&mut self, l: &str) {
        let t = l.trim();
        if t == "//" {
            self.emit();
            return;
        }
        if t.is_empty() {
            return;
        }
        let is_key_line = !l.starts_with([' ', '\t']) && split_key_mb(t).is_some();
        if self.in_peaks && !is_key_line {
            let mode = self.comma_mode();
            if let Some(c) = self.cur.as_mut() {
                c.peaks_text(t, mode, &mut self.ev, &mut self.stats);
            }
            return;
        }
        let Some((k, v)) = split_key_mb(t) else {
            return;
        };
        if k == "ACCESSION" && self.cur.as_ref().is_some_and(|c| c.has(K::Accession)) {
            self.emit();
        }
        self.in_peaks = false;
        if self.cur.is_none() {
            self.cur = Some(self.new_rec());
        }
        let Some(c) = self.cur.as_mut() else { return };
        let v = v.trim();
        if k == "PK$PEAK" {
            self.in_peaks = true;
        } else if k == "PK$NUM_PEAK" {
            c.stated = v.parse().unwrap_or(0);
        } else if let Some((_, key)) = MASSBANK.iter().find(|(line, _)| *line == k) {
            c.field(*key, v);
        } else if let Some((sub, x)) = v.split_once(char::is_whitespace) {
            let named =
                |(line, name, _): &&(&str, &str, K)| *line == k && sub.eq_ignore_ascii_case(name);
            if let Some((_, _, key)) = MASSBANK_SUB.iter().find(named) {
                c.field(*key, x.trim());
            }
        }
    }

    // ------------------------------------------------ JSON (array of objects, or objects one after the other)
    fn push_json(&mut self, data: &[u8]) {
        for &b in data {
            if self.depth == 0 {
                if b == b'{' {
                    self.depth = 1;
                    self.in_str = false;
                    self.esc = false;
                    self.obj.clear();
                    self.obj_skip = false;
                    self.obj.push(b);
                }
                continue;
            }
            if !self.obj_skip {
                if self.obj.len() >= MAX_OBJECT {
                    self.obj_skip = true;
                    self.obj.clear();
                    self.obj.shrink_to_fit();
                    self.stats.dropped += 1;
                    self.stats.broken += 1;
                } else {
                    self.obj.push(b);
                }
            }
            if self.in_str {
                if self.esc {
                    self.esc = false;
                } else if b == b'\\' {
                    self.esc = true;
                } else if b == b'"' {
                    self.in_str = false;
                }
                continue;
            }
            match b {
                b'"' => self.in_str = true,
                b'{' | b'[' => self.depth += 1,
                b'}' | b']' => {
                    self.depth -= 1;
                    if self.depth == 0 {
                        if !self.obj_skip {
                            let o = std::mem::take(&mut self.obj);
                            self.json_object(&o);
                            self.obj = o;
                            self.obj.clear();
                        }
                        self.obj_skip = false;
                    }
                }
                _ => {}
            }
        }
    }

    fn json_object(&mut self, bytes: &[u8]) {
        let v: Value = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(_) => {
                self.stats.dropped += 1;
                self.stats.broken += 1;
                return;
            }
        };
        let mut rec = self.new_rec();
        flatten(&v, &mut rec, 0);
        let s = finish(
            &mut rec,
            &mut self.stats,
            false,
            CommaMode::Undecided,
            &mut self.ev,
        );
        rec.reset();
        self.spare = Some(rec);
        if let Some(s) = s {
            (self.cb)(s);
        }
    }
}

/// Whether a line starts like a number: a peak, not a key.
fn starts_number(t: &str) -> bool {
    t.starts_with(|c: char| c == '-' || c == '+' || c == '.' || c.is_ascii_digit())
}

/// `KEY<sep>value` where KEY starts with a letter and goes on with letters, digits, spaces, «_», «-» and the signs of «Precursor m/z» and «Collision energy (eV)».
fn split_key(t: &str, sep: char) -> Option<(&str, &str)> {
    let i = t.find(sep)?;
    let k = &t[..i];
    let mut ch = k.chars();
    let first = ch.next()?;
    let ok = (first.is_ascii_alphabetic() || (sep == '=' && first == '_'))
        && k.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || c == ' '
                || c == '_'
                || matches!(c, '-' | '/' | '(' | ')' | '.')
                || (sep == ':' && c == '#')
        });
    ok.then(|| (k.trim_end(), &t[i + sep.len_utf8()..]))
}

/// MassBank keys («CH$NAME», «AC$MASS_SPECTROMETRY», «LICENSE») end at the first colon.
fn split_key_mb(t: &str) -> Option<(&str, &str)> {
    let i = t.find(':')?;
    let k = &t[..i];
    (!k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '$' || c == '_'))
    .then(|| (k, &t[i + 1..]))
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) if a.iter().all(|x| !x.is_object() && !x.is_array()) => {
            a.first().and_then(scalar)
        }
        _ => None,
    }
}

/// Peaks from `[[mz, i], …]`, a JSON string of that, or «mz:i mz:i» / «mz i;mz i» text.
fn peaks_from(v: &Value, rec: &mut Rec) {
    match v {
        Value::Object(o) => parallel_peaks(o, rec),
        Value::Array(a) => {
            for p in a {
                if let Value::Array(pair) = p {
                    if let (Some(m), Some(i)) =
                        (pair.first().and_then(num_of), pair.get(1).and_then(num_of))
                    {
                        rec.peak(m, i);
                    }
                } else if let Value::Object(o) = p {
                    let m = o.get("mz").or_else(|| o.get("m/z")).and_then(num_of);
                    let i = o.get("intensity").or_else(|| o.get("i")).and_then(num_of);
                    if let (Some(m), Some(i)) = (m, i) {
                        rec.peak(m, i);
                    }
                }
            }
        }
        Value::String(s) => {
            let t = s.trim();
            if t.starts_with('[') {
                if let Ok(j) = serde_json::from_str::<Value>(t)
                    && j.is_array()
                {
                    peaks_from(&j, rec);
                }
            } else if t.contains([';', '\n']) {
                let mut ev = CommaEvidence::default();
                let mut st = Stats::default();
                t.split('\n')
                    .for_each(|l| rec.peaks_text(l, CommaMode::Undecided, &mut ev, &mut st));
            } else {
                for seg in t.split([' ', ';', '\n', '\t']).filter(|x| !x.is_empty()) {
                    let b = seg.as_bytes();
                    let mut pos = 0;
                    if let (Some(m), Some(i)) = (next_number(b, &mut pos), next_number(b, &mut pos))
                    {
                        rec.peak(m, i);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Peaks as two lists of equal length, `"mz"` or `"mzs"` and `"intensities"` or `"intensity"` (PROXI and matchms objects).
fn parallel_peaks(o: &serde_json::Map<String, Value>, rec: &mut Rec) {
    let list = |keys: [&str; 2]| keys.iter().find_map(|k| o.get(*k)?.as_array());
    let (Some(m), Some(i)) = (list(["mz", "mzs"]), list(["intensities", "intensity"])) else {
        return;
    };
    if m.len() == i.len() {
        for (m, i) in m.iter().zip(i) {
            if let (Some(m), Some(i)) = (num_of(m), num_of(i)) {
                rec.peak(m, i);
            }
        }
    }
}

fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Fills the record: scalar members of this level first, then `metaData` name/value lists, then the nested objects (MoNA «compound»).
fn flatten(v: &Value, rec: &mut Rec, depth: u32) {
    let Value::Object(o) = v else { return };
    if depth > 4 {
        return;
    }
    if rec.mz.is_empty() {
        parallel_peaks(o, rec);
    }
    for (k, val) in o {
        let key = key_of(k);
        if matches!(key.as_str(), "peaks" | "peaksjson" | "spectrum") {
            if rec.mz.is_empty() {
                peaks_from(val, rec);
            }
        } else if let (true, Value::Array(a)) =
            (matches!(key.as_str(), "collisionenergy" | "ce"), val)
        {
            // stepped energies: all of them, not the first one
            let all: Vec<String> = a.iter().filter_map(scalar).collect();
            rec.field_str(&key, &all.join(", "));
        } else if let Some(s) = scalar(val) {
            rec.field_str(&key, &s);
        }
    }
    for (k, val) in o {
        let key = key_of(k);
        if let Value::Array(a) = val {
            if key == "names"
                && let Some(n) = a.iter().find_map(|x| x.get("name").and_then(scalar))
            {
                rec.field(K::Name, &n);
            }
            for item in a {
                if let Value::Object(m) = item
                    && let (Some(n), Some(val)) = (
                        m.get("name").and_then(scalar),
                        m.get("value").and_then(scalar),
                    )
                    && m.len() <= 6
                    && m.contains_key("value")
                {
                    rec.field_str(&key_of(&n), &val);
                }
            }
        }
    }
    for (k, val) in o {
        match val {
            Value::Object(_) => flatten(val, rec, depth + 1),
            Value::Array(a)
                if matches!(
                    key_of(k).as_str(),
                    "compound" | "library" | "submitter" | "meta"
                ) =>
            {
                for x in a {
                    flatten(x, rec, depth + 1);
                }
            }
            _ => {}
        }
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
