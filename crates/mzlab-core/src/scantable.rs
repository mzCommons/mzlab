//! The scan table of an mzML: what `mzlab/reader/mzml.py` (`Run._index`, `_read_header`, `_link_parents`) reads from the headers of the
//! spectra, written as the compact JSON rows of `SCAN_COLUMNS` that the `.mzidx` stores. Only the
//! header of each spectrum (up to `<binaryDataArrayList`) is read; a file that names no analyzer also has a few spectra decoded (`resolution`). Text is searched as the Python regular expressions do, without a
//! regex engine (it would cost size in the WASM).

use std::sync::Arc;

use crate::budget::MemBudget;
use crate::error::Result;
use crate::estimate;
use crate::idxread::ReadAt;
use crate::readers::Position;
use head_read::read_head;

mod resolution;
pub use resolution::FROM_DATA;
pub(crate) use resolution::{reader_names_it, IMAGE_CURRENT};

const ANALYZERS: [&str; 6] = ["FTMS", "ITMS", "TOFMS", "ASTMS", "TQMS", "SQMS"];

#[derive(Debug, Clone, Default)]
struct Prec {
    target: Option<f64>,
    lo: Option<f64>,
    hi: Option<f64>,
    selected: Option<f64>,
    charge: Option<i64>,
    refer: Option<Arc<str>>,
    act: Option<&'static str>,
    ce: Option<f64>,
    pint: Option<f64>,
}

/// What only a scan with a precursor (or a vendor file) has: kept behind one pointer so that a survey scan does not carry the room for it.
#[derive(Debug, Clone, Default)]
pub struct Detail {
    pub precursor: Option<f64>,
    ce: Option<f64>,
    iso: Option<(f64, f64)>,
    act: Option<Arc<str>>,
    pint: Option<f64>,
    path: Option<Vec<(f64, String, f64)>>,
    precs: Vec<Prec>,
    charge: Option<i64>,
}

impl Detail {
    const EMPTY: Detail = Detail {
        precursor: None,
        ce: None,
        iso: None,
        act: None,
        pint: None,
        path: None,
        precs: Vec::new(),
        charge: None,
    };

    /// Gives back the room that `push` left in the lists (a `Vec` takes room for four precursors at the first one, 576 bytes).
    fn shrink(&mut self) {
        self.precs.shrink_to_fit();
        if let Some(p) = self.path.as_mut() {
            p.shrink_to_fit();
        }
    }

    /// Whether the scan has nothing of what a `Detail` holds (then it has none).
    fn is_empty(&self) -> bool {
        self.precursor.is_none()
            && self.ce.is_none()
            && self.iso.is_none()
            && self.act.is_none()
            && self.pint.is_none()
            && self.path.is_none()
            && self.precs.is_empty()
            && self.charge.is_none()
    }
}

/// Where a scan of a vendor file lies: the number of the scan in `Lettore::index` and its place (written in place of `start`, `end`).
#[derive(Debug, Clone, Copy)]
pub struct Where {
    pub k: usize,
    pub position: Option<Position>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub start: u64,
    pub end: u64,
    /// A row of a vendor file (`mzidx_reader::rows_json`).
    pub at: Option<Box<Where>>,
    pub level: u8,
    pub rt: f64,
    pub polarity: i8,
    pub tic: f64,
    /// The filter string, shared by all the rows that have the same text (`Rows::intern`).
    pub filter: Arc<str>,
    pub profile: bool,
    parent: Option<usize>,
    res: Option<f64>,
    /// The analyzer: one of `ANALYZERS`, `FROM_DATA`, or `?`.
    pub an: &'static str,
    /// The native id, the same allocation as the key of `Rows::level_of`.
    pub native: Arc<str>,
    /// Scan type that is not a plain full or product-ion scan (`PREC`, `NL`, `NG`, `EMC`, `TDF`, `ER`): see `kind_of`.
    pub kind: Option<&'static str>,
    /// The mobility of the whole scan (a scan attribute) and its unit (`k0` or `ms`).
    pub mob: Option<(f64, &'static str)>,
    /// The ion injection (fill) time of the scan in ms (`MS:1000927`), when the file states one: column 23 of the row.
    pub fill: Option<f32>,
    /// The start time (minutes) of the last scan of a combined spectrum (sum, median or mean of scans): where its time range ends, column 24 of the row.
    pub rt_end: Option<f64>,
    detail: Option<Box<Detail>>,
}

impl Row {
    /// The resolving power the scan declares, if any.
    pub fn resolving_power(&self) -> Option<f64> {
        self.res
    }
    fn d(&self) -> &Detail {
        static NONE: Detail = Detail::EMPTY;
        self.detail.as_deref().unwrap_or(&NONE)
    }

    /// The precursor m/z of the scan.
    pub fn precursor(&self) -> Option<f64> {
        self.d().precursor
    }
}

/// The table, with what the `run` object of the metadata needs.
#[derive(Debug, Default)]
pub struct Table {
    pub rows: Vec<Row>,
    pub nce: bool,
    pub hr1: bool,
    pub n_chromatograms: usize,
    /// The header of each chromatogram of an mzML, in file order (`chromlist`): the index keeps it in `run`, so that opening the file does not scan the tail; `None` for a vendor file.
    pub chromatograms: Option<Vec<crate::mzmlhead::Chrom>>,
    /// Lowest and highest m/z of the scan windows the method declares for the first 50 survey scans (`Run.scan_window_ms1`).
    pub window: Option<(f64, f64)>,
    /// Scans the file declares in `<spectrumList count>` less the optical (DAD) spectra it holds (0 when it does not say); a short count may also be a closed file with an incorrect count.
    pub declared: usize,
    /// Where the optical (DAD) spectra of the list start and end: they are not rows.
    pub optical: Vec<(u64, u64)>,
    /// No scan of the file states a retention time: every `rt` is a 0 that stands for "not stated".
    pub no_times: bool,
}

/// The scan windows of the first 50 survey scans, as their union.
#[derive(Default)]
pub(crate) struct DeclaredWindow {
    pub span: Option<(f64, f64)>,
    surveys: usize,
}

impl DeclaredWindow {
    /// From the window a reader gives (the one the header would say).
    pub fn note_span(&mut self, w: Option<(f64, f64)>, level: u8) {
        if level != 1 || self.surveys >= 50 {
            return;
        }
        self.surveys += 1;
        if let Some((a, z)) = w {
            self.span = Some(self.span.map_or((a, z), |(lo, hi)| (lo.min(a), hi.max(z))));
        }
    }
}

impl Table {
    /// The `run` object of the index metadata (`scan_window` only when the scans declare one).
    pub fn run_json(&self) -> String {
        let w = self.window.map_or(String::new(), |(a, b)| {
            format!(",\"scan_window\":[{a:?},{b:?}]")
        });
        let list = crate::chromlist::run_part(self.chromatograms.as_deref());
        let untimed = if self.no_times { ",\"no_times\":true" } else { "" };
        format!(
            "{{\"nce\":{},\"hr1\":{},\"n_chromatograms\":{}{w}{list}{untimed}}}",
            self.nce, self.hr1, self.n_chromatograms
        )
    }
}

/// The scan type of a spectrum, from the CV term of its header (`MS:1000341` precursor ion, `MS:1000326` constant neutral loss, `MS:1000325`
/// constant neutral gain, `MS:1000789` enhanced multiply charged `EMC`, `MS:1000790` time-delayed fragmentation `TDF`, `MS:1000791` enhanced resolution `ER`) or, when the
/// header says nothing, from a Thermo filter token (`pr`, `cnl`, `cng`). Never from a name.
fn kind_of(has: impl Fn(&str) -> bool, filter: &str) -> Option<&'static str> {
    const TERMS: [(&str, &str); 6] = [
        ("MS:1000341", "PREC"),
        ("MS:1000326", "NL"),
        ("MS:1000325", "NG"),
        ("MS:1000789", "EMC"),
        ("MS:1000790", "TDF"),
        ("MS:1000791", "ER"),
    ];
    if let Some((_, k)) = TERMS.iter().find(|(acc, _)| has(acc)) {
        return Some(k);
    }
    filter
        .split_whitespace()
        .find_map(|w| match w.to_ascii_lowercase().as_str() {
            "pr" => Some("PREC"),
            "cnl" => Some("NL"),
            "cng" => Some("NG"),
            _ => None,
        })
}

/// The mobility of a scan from its header: the scan attribute `MS:1002815` (inverse reduced, `k0`) or `MS:1002476` (drift time, `ms`).
pub(crate) fn mobility_of_terms(t: &crate::spechead::Terms) -> Option<(f64, &'static str)> {
    [("MS:1002815", "k0"), ("MS:1002476", "ms")]
        .into_iter()
        .find_map(|(acc, u)| t.float(acc).map(|v| (v, u)))
}

/// The ion injection time of a scan in ms (`MS:1000927`): a positive, finite number, else none (a zero or negative time states nothing).
pub(crate) fn fill_of_terms(t: &crate::spechead::Terms) -> Option<f32> {
    t.float("MS:1000927")
        .filter(|v| *v > 0.0 && v.is_finite())
        .map(|v| v as f32)
}

fn float(s: &str) -> Option<f64> {
    s.trim().parse().ok()
}

/// `value="..."` of the first attribute of that name in a tag-like text.
fn attr<'a>(t: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!("{name}=\"");
    let s = t.find(&pat)? + pat.len();
    let e = t[s..].find('"')?;
    Some(&t[s..s + e])
}

fn precursor_of(st: &crate::spechead::Stage, refer: Option<Arc<str>>) -> Prec {
    let (lo, hi) = st.edges();
    Prec {
        target: st.target(),
        lo,
        hi,
        selected: st.selected(),
        charge: st.charge().filter(|c| *c != 0.0).map(|c| c as i64),
        refer,
        act: st.method(),
        ce: st.energy(),
        pint: st.intensity(),
    }
}

/// `_filter_path`: `(\d+\.\d+)@([a-z]+)(\d+\.\d+)` (case-insensitive) in a Thermo filter string.
pub(crate) fn filter_path(f: &str) -> Option<Vec<(f64, String, f64)>> {
    if !f.contains('@') {
        return None;
    }
    let b = f.as_bytes();
    let num = |mut i: usize| -> Option<(usize, usize)> {
        // \d+\.\d+ starting at i
        let s = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == s || b.get(i) != Some(&b'.') {
            return None;
        }
        i += 1;
        let d = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == d {
            return None;
        }
        Some((s, i))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit()
            && let Some((s, e)) = num(i)
        {
            if b.get(e) == Some(&b'@') {
                let mut j = e + 1;
                while j < b.len() && b[j].is_ascii_alphabetic() {
                    j += 1;
                }
                if j > e + 1
                    && let Some((s2, e2)) = num(j)
                {
                    out.push((
                        f[s..e].parse().unwrap_or(0.0),
                        f[e + 1..j].to_ascii_uppercase(),
                        f[s2..e2].parse().unwrap_or(0.0),
                    ));
                    i = e2;
                    continue;
                }
            }
            i = e;
            continue;
        }
        i += 1;
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn path_key(p: &[(f64, String, f64)]) -> Vec<(i64, String, u64)> {
    p.iter()
        .map(|(m, a, ce)| (m.round_ties_even() as i64, a.clone(), ce.to_bits()))
        .collect()
}

fn activation_in_filter(f: &str) -> Option<String> {
    let lo = f.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lo[from..].find('@') {
        let at = from + i + 1;
        for a in ["hcd", "cid", "etd", "ecd", "pqd", "uvpd"] {
            if lo[at..].starts_with(a) {
                return Some(a.to_ascii_uppercase());
            }
        }
        from = at;
    }
    None
}

/// The immediate precursor among `precs` (`spechead::immediate`).
fn immediate<'a>(
    precs: &'a [Prec],
    path: &Option<Vec<(f64, String, f64)>>,
    level: u8,
    level_of: &std::collections::HashMap<Arc<str>, u8>,
) -> Option<&'a Prec> {
    let stages: Vec<_> = precs
        .iter()
        .map(|e| (e.target, e.selected, e.refer.as_deref()))
        .collect();
    let last = path.as_ref().map(|p| p[p.len() - 1].0);
    crate::spechead::immediate(&stages, level, last, &|r| level_of.get(r).copied())
        .map(|i| &precs[i])
}

fn analyzer_from_components(names: &[String]) -> &'static str {
    let low = names
        .iter()
        .map(|n| n.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    if names.iter().any(|n| n == FROM_DATA) {
        return FROM_DATA;
    }
    let n_q = low.matches("quadrupole").count();
    // an FT-ICR cell (MS:1000079 "fourier transform ion cyclotron resonance mass spectrometer") is high resolution like the Orbitrap,
    // also behind a quadrupole (Q-FT-ICR) or a linear trap
    if low.contains("orbitrap") || low.contains("cyclotron") {
        "FTMS"
    } else if low.contains("time-of-flight") || low.contains("time of flight") {
        "TOFMS"
    } else if low.contains(IMAGE_CURRENT) {
        "FTMS"
    } else if n_q >= 2 {
        "TQMS"
    } else if low.contains("ion trap") {
        "ITMS"
    } else if n_q > 0 {
        "SQMS"
    } else {
        "?"
    }
}

/// `mass_profile(scans)["hr"]` of the survey scans.
fn is_hr(rows: &[&Row]) -> bool {
    hr_of(&rows.iter().map(|r| (r.an, r.res)).collect::<Vec<_>>())
}

/// `is_hr` on the analyzer and resolving power of each survey row: what `readerxic` keeps of the rows it does not hold.
pub(crate) fn hr_of(rows: &[(&'static str, Option<f64>)]) -> bool {
    if rows.is_empty() {
        return false;
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for r in rows {
        let a = if r.0.is_empty() { "?" } else { r.0 };
        match counts.iter_mut().find(|(k, _)| *k == a) {
            Some(c) => c.1 += 1,
            None => counts.push((a, 1)),
        }
    }
    let mut best = counts[0];
    for c in &counts[1..] {
        if c.1 > best.1 {
            best = *c;
        }
    }
    match best.0 {
        "FTMS" | "TOFMS" | "ASTMS" | FROM_DATA => true,
        "?" => {
            let mut res: Vec<f64> = rows
                .iter()
                .filter_map(|r| r.1)
                .filter(|v| *v != 0.0)
                .collect();
            crate::sortc::by(&mut res, |a, b| a.total_cmp(b));
            !res.is_empty() && res[res.len() / 2] >= 10000.0
        }
        _ => false,
    }
}

impl<R: ReadAt> Source<'_, R> {
    /// Whether the first and the last offset of a list start a `<spectrum` tag.
    fn starts_spectra(&mut self, offs: &[u64]) -> Result<bool> {
        for o in [offs[0], *offs.last().unwrap()] {
            if o + 10 > self.size || !is_spectrum_tag(&self.read(o, o + 10)?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `_spectrum_offsets`
    fn offsets(&mut self) -> Result<Option<Vec<u64>>> {
        let n = self.size;
        let tail = self.read(n.saturating_sub(2048), n)?;
        let Some(p) = find(&tail, b"<indexListOffset>") else {
            return Ok(None);
        };
        let after = &tail[p + 17..];
        let digits: Vec<u8> = after
            .iter()
            .copied()
            .skip_while(|c| c.is_ascii_whitespace())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let Ok(off) = std::str::from_utf8(&digits).unwrap_or("").parse::<u64>() else {
            return Ok(None);
        };
        // a real list is a few dozen bytes per scan; a stale offset near the start would read the whole file
        if off >= n || n - off > INDEX_LIST_CAP {
            return Ok(None);
        }
        let blob = self.read(off, n)?;
        let Some(a) = find(&blob, b"<index name=\"spectrum\"") else {
            return Ok(None);
        };
        let Some(gt) = blob[a..].iter().position(|c| *c == b'>') else {
            return Ok(None);
        };
        let body = &blob[a + gt + 1..];
        let end = find(body, b"</index>").unwrap_or(body.len());
        let body = &body[..end];
        let mut offs = Vec::new();
        let mut i = 0;
        while let Some(p) = find(&body[i..], b"<offset") {
            let s = i + p;
            let Some(g) = body[s..].iter().position(|c| *c == b'>') else {
                break;
            };
            let t: Vec<u8> = body[s + g + 1..]
                .iter()
                .copied()
                .skip_while(|c| c.is_ascii_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(v) = std::str::from_utf8(&t).unwrap_or("").parse::<u64>() {
                offs.push(v);
            }
            i = s + g + 1;
        }
        if offs.is_empty() || offs.windows(2).any(|w| w[1] <= w[0]) {
            return Ok(None);
        }
        if !self.starts_spectra(&offs)? {
            return Ok(None);
        }
        Ok(Some(offs))
    }
}

mod source;
use source::{find, is_spectrum_tag, Source};

/// Largest index list that is read (128 MiB, about 3 million scans); a longer one is taken as a stale offset and the file is walked.
const INDEX_LIST_CAP: u64 = 128 << 20;
mod analyzer;
mod guess;
mod head_read;
mod inert;
pub(crate) use inert::extra_inerte;
mod json;
mod listed_check;
mod rows;
#[cfg(test)]
mod tests_activations;
mod undeclared;

pub use guess::HrGuess;
pub use json::Columns;
use rows::Head;
pub(crate) use rows::Rows;

/// The terms of a spectrum of the optical detector: `MS:1000804` and its children emission and absorption.
const OPTICAL: [&str; 3] = ["MS:1000804", "MS:1000805", "MS:1000806"];

fn push(rows: &mut Rows, a: u64, b: u64, h: &[u8]) {
    // a header is nearly always valid UTF-8: the plain check first, the lossy copy only for a damaged one
    match std::str::from_utf8(h) {
        Ok(text) => rows.spectrum(a, b, text),
        Err(_) => rows.spectrum(a, b, &String::from_utf8_lossy(h)),
    }
}

/// Reads the headers of the spectra whose offsets the file lists: the end of the last spectrum, or `None` when it cannot be found.
fn read_listed<R: ReadAt>(
    src: &mut Source<'_, R>,
    offs: &[u64],
    rows: &mut Rows,
) -> Result<Option<u64>> {
    let size = src.size;
    let mut last_end = 0u64;
    if let Some(last) = listed_check::end_tag(src, *offs.last().unwrap())? {
        let limits: Vec<u64> = offs[1..]
            .iter()
            .copied()
            .chain(std::iter::once(last))
            .collect();
        // the start of the next header, read together with the tail of the spectrum before it (each read is a call into OPFS on the site)
        let mut ahead: Vec<u8> = Vec::new();
        let mut first = None;
        if listed_check::one_before(src, offs[0])? {
            return Ok(None);
        }
        for (i, (&a, &limit)) in offs.iter().zip(&limits).enumerate() {
            let mut n: u64 = 4096;
            let mut pre = Some(std::mem::take(&mut ahead));
            let (chunk, c) = loop {
                let end = (a + n).min(limit);
                let want = (end.min(size) - a) as usize;
                let chunk = match pre.take() {
                    Some(mut p) if !p.is_empty() && p.len() >= want => {
                        p.truncate(want);
                        p
                    }
                    _ => src.read(a, end)?,
                };
                let c = find(&chunk, b"<binaryDataArrayList");
                if c.is_some() || a + n >= limit {
                    break (chunk, c);
                }
                if n >= 1 << 20 {
                    return Ok(None); // the walk handles long headers within its budget
                }
                n *= 4;
            };
            let b = match c {
                None => {
                    let Some((_, end)) = source::spectrum_end(&chunk) else {
                        return Ok(None);
                    };
                    a + end as u64
                }
                Some(_) => {
                    let from = limit.saturating_sub(64).max(a);
                    // `limit` is where the next spectrum starts
                    let more = offs
                        .get(i + 1)
                        .map_or(0, |_| 4096.min(limits[i + 1] - limit));
                    let mut blk = src.read(from, limit + more)?;
                    let cut = blk.len().min((limit - from) as usize);
                    ahead = blk.split_off(cut);
                    let Some(end) = listed_check::tail_end(&blk) else {
                        return Ok(None);
                    };
                    from + end as u64
                }
            };
            if listed_check::skipped(&mut first, i, &chunk) {
                return Ok(None);
            }
            push(rows, a, b, &chunk[..c.unwrap_or(chunk.len())]);
            last_end = b;
        }
        return Ok((!listed_check::more_after(src, last_end)?).then_some(last_end));
    }
    Ok(None)
}

/// Finds the spectra by walking the file (no list of offsets); the estimate of the table is made every `EVERY` scans. Returns the end of the last one.
fn read_walked<R: ReadAt>(
    src: &mut Source<'_, R>,
    rows: &mut Rows,
    budget: Option<&MemBudget>,
) -> Result<u64> {
    let size = src.size;
    let mut last_end = 0u64;
    let mut pos = 0u64;
    let mut buf: Vec<u8> = Vec::new();
    let mut buf_off = 0u64;
    while let Some(a) = src.next_markup(&mut buf, &mut buf_off, pos, None)? {
        if let Some(b) = budget {
            estimate::check_walk(b, rows.len(), a, size)?;
        }
        let mut from = (a - buf_off) as usize;
        let mut end = source::spectrum_end(&buf[from..]);
        if end.is_none() && from > 0 && buf_off + (buf.len() as u64) < size {
            // Start the next block at this scan so its successors share the read.
            let old = std::mem::replace(&mut buf, src.read(a, a + (1 << 20))?);
            src.give(old);
            (buf_off, from) = (a, 0);
            end = source::spectrum_end(&buf);
        }
        let chunk = &buf[from..];
        let b = if let Some((p, after)) = end {
            let hdr_end = find(&chunk[..p], b"<binaryDataArrayList").unwrap_or(p);
            push(rows, a, a + after as u64, &chunk[..hdr_end]);
            a + after as u64
        } else {
            let (close, end) = match src.close_span(a + 1, source::SPECTRUM_END)? {
                Some(span) => span,
                // the last spectrum lost its end tag: it ends with the list, and a file cut inside it does not count it
                None => match src.close_span(a, b"</spectrumList")? {
                    Some((list, _)) => (list, list),
                    None => break,
                },
            };
            if let Some(h) = source::closing(chunk, b"<binaryDataArrayList") {
                push(rows, a, end, &chunk[..h]);
            } else {
                // A block boundary in the header: locate the binary section
                // without growing a buffer over the rest of the spectrum.
                let mut header = Source {
                    r: &mut *src.r,
                    size: close,
                    spare: Vec::new(),
                };
                let mut off = a;
                let stop = header
                    .next_markup(&mut Vec::new(), &mut off, a, Some(b"<binaryDataArrayList"))?
                    .unwrap_or(close);
                if let Some(b) = budget {
                    let bytes = usize::try_from(stop - a).unwrap_or(usize::MAX);
                    let need = estimate::table_bytes(rows.len()).saturating_add(bytes);
                    if need > b.left() {
                        return Err(crate::budget::refusal("table", need, b.left()));
                    }
                }
                push(rows, a, end, &src.read(a, stop)?);
            }
            end
        };
        last_end = b;
        pos = b;
    }
    Ok(last_end)
}

/// Reads the scan table of an mzML of `size` bytes.
pub fn read<R: ReadAt>(r: &mut R, size: u64) -> Result<Table> {
    read_in(r, size, None)
}

/// `read` as the headers are written, without the two looks at the peaks (`undeclared`): for a reader that only takes the spans and the header fields.
/// With what the read lost, as `read_counted`.
pub fn read_written<R: ReadAt>(r: &mut R, size: u64) -> Result<Counted> {
    let mut src = Source {
        r,
        size,
        spare: Vec::new(),
    };
    counted(&mut src, None)
}

/// `read` that refuses in order (`error.memoryBudget`, phase `table`) when the rows would not fit in `budget`: the estimate (`stima`) is made from the
/// count of the spectra in the index of offsets before the first row is kept, or from the progress of the walk when the file has no index.
pub fn read_in<R: ReadAt>(r: &mut R, size: u64, budget: Option<&MemBudget>) -> Result<Table> {
    Ok(read_counted(r, size, budget)?.0)
}

/// A table and what its read lost.
pub type Counted = (Table, crate::readers::Losses);

/// Preserve the reason for a short count for both immediate and deferred upload metadata.
pub(crate) fn read_counted<R: ReadAt>(
    r: &mut R,
    size: u64,
    budget: Option<&MemBudget>,
) -> Result<Counted> {
    let mut src = Source {
        r,
        size,
        spare: Vec::new(),
    };
    let (mut table, losses) = counted(&mut src, budget)?;
    undeclared::mark_lock_mass(&mut src, &mut table);
    undeclared::name_functions(&mut table.rows);
    resolution::from_data(&mut src, &mut table);
    Ok((table, losses))
}

/// The table of the headers alone, and what the read lost.
fn counted<R: ReadAt>(src: &mut Source<'_, R>, budget: Option<&MemBudget>) -> Result<Counted> {
    let size = src.size;
    let mut rows = Rows::with(read_head(src)?);

    // the spans of the spectra
    let offs = src.offsets()?;
    if let Some(o) = &offs {
        if let Some(b) = budget {
            estimate::check_table(b, o.len())?;
        }
        rows.reserve(o.len());
    }
    // each header becomes its row as soon as it is read: keeping the headers of every spectrum (about 1.5 KB each) would hold hundreds of MB
    let listed = match &offs {
        Some(o) => read_listed(src, o, &mut rows)?,
        None => None,
    };
    let last_end = match listed {
        Some(e) => e,
        None => {
            // a list set aside (`listed_check`) may have filled rows already
            if offs.is_some() {
                rows = Rows::with(read_head(src)?);
            }
            read_walked(src, &mut rows, budget)?
        }
    };
    // the tail follows the last complete spectrum: the headers it holds go to the index (`chromlist`), and the table counts them
    let chroms = crate::mzmlhead::Mzml::new(&mut *src.r, size).chromatograms(last_end)?;
    let odd = rows.odd_rows();
    let (table, damaged) = finished(rows.finish(chroms.len(), Some(chroms)));
    let read = table.rows.len();
    let cause = if read < table.declared && src.mzml_closed(last_end)? {
        crate::mzml::FEWER
    } else {
        crate::readers::TRUNCATED
    };
    let losses =
        crate::readers::Losses::of(table.declared, read, cause).with_damaged(damaged + odd, 0).with_no_times(table.no_times);
    Ok((table, losses))
}

/// A NaN or infinite retention time or TIC of a row reads 0 and the row is counted (`readers::SPECTRUM_DAMAGED`): a damaged header is flagged, never a
/// refusal of the file, and the NaN never reaches the index, the TIC or the charts (the parser reads the spectrum's own RT the same way).
fn finished(mut t: Table) -> (Table, usize) {
    let mut bad = 0;
    for r in t.rows.iter_mut() {
        if !(r.rt.is_finite() && r.tic.is_finite()) {
            bad += 1;
            for x in [&mut r.rt, &mut r.tic] {
                if !x.is_finite() {
                    *x = 0.0;
                }
            }
        }
    }
    (t, bad)
}

#[cfg(test)]
mod tests_header;
#[cfg(test)]
mod tests_listed;
#[cfg(test)]
pub(crate) mod tests_undeclared;
#[cfg(test)]
mod tests_variants;
#[cfg(test)]
mod tests_walk;
#[cfg(test)]
mod tests_window;
