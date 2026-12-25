//! Streaming pre-scan of numeric fields and peak lines to establish file-wide comma evidence.
//! Names, titles, comments, and formulas are skipped so strings like `1,2-dichloroethane` never bias numbers.

use super::lines;
use super::num::{numeric_prefix, CommaEvidence};
use super::Format;

fn is_numeric_key(raw_key: &str) -> bool {
    let mut k = String::with_capacity(raw_key.len());
    for c in raw_key.chars() {
        if !c.is_whitespace() && c != '_' && c != '-' {
            k.push(c.to_ascii_lowercase());
        }
    }
    matches!(
        k.as_str(),
        "precursormz"
            | "precursor"
            | "precursorslash"
            | "pepmass"
            | "precursorm/z"
            | "rt"
            | "rtinseconds"
            | "rtinminutes"
            | "retentiontime"
            | "retentiontimemin"
            | "ri"
            | "kovats"
            | "kovatsri"
            | "retentionindex"
    )
}

pub(super) struct CommaScanner {
    fmt: Format,
    line: Vec<u8>,
    skipping: bool,
    in_peaks: bool,
    ev: CommaEvidence,
}

impl CommaScanner {
    pub(super) fn new(fmt: Format) -> Self {
        CommaScanner {
            fmt,
            line: Vec::new(),
            skipping: false,
            in_peaks: false,
            ev: CommaEvidence::default(),
        }
    }

    pub(super) fn push(&mut self, data: &[u8]) {
        if self.fmt == Format::Json {
            return;
        }
        let mut start = 0;
        for (i, &b) in data.iter().enumerate() {
            if b == b'\n' {
                self.add(data.get(start..i).unwrap_or_default());
                self.end_line();
                start = i + 1;
            }
        }
        self.add(data.get(start..).unwrap_or_default());
    }

    fn add(&mut self, part: &[u8]) {
        if self.skipping {
            return;
        }
        if self.line.len() + part.len() > super::MAX_LINE {
            self.skipping = true;
            self.line.clear();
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
        let s = super::text::decode_line(&bytes);
        let s = s.strip_suffix('\r').unwrap_or(&s);
        self.scan_line(s);
        self.line = bytes;
        self.line.clear();
    }

    fn scan_line(&mut self, raw: &str) {
        let t = raw.trim().trim_start_matches('\u{feff}');
        if t.is_empty() {
            self.in_peaks = false;
            return;
        }
        if self.fmt == Format::Mgf {
            if super::starts_with_ci(t, "BEGIN IONS") || super::starts_with_ci(t, "END IONS") {
                self.in_peaks = false;
                return;
            }
            if !lines::starts_number(t)
                && let Some((k, v)) = lines::split_key(t, '=')
            {
                if is_numeric_key(k)
                    && let Some(first) = v.split_whitespace().next()
                    && let Some(p) = numeric_prefix(first)
                {
                    self.ev.note_token(p);
                }
                return;
            }
        } else if self.fmt == Format::MassBank {
            if t == "//" {
                self.in_peaks = false;
                return;
            }
            if !raw.starts_with([' ', '\t'])
                && let Some((k, v)) = lines::split_key_mb(t)
            {
                self.in_peaks = k == "PK$PEAK";
                if let Some((sub, rest)) = v.trim().split_once(char::is_whitespace)
                    && is_numeric_key(sub)
                    && let Some(p) = numeric_prefix(rest)
                {
                    self.ev.note_token(p);
                }
                return;
            }
            if !self.in_peaks {
                return;
            }
        } else if !lines::starts_number(t)
            && let Some((k, v)) = lines::split_key(t, ':')
        {
            if k.eq_ignore_ascii_case("num peaks") || k.eq_ignore_ascii_case("numpeaks") {
                self.in_peaks = true;
            } else {
                if k.eq_ignore_ascii_case("name") {
                    self.in_peaks = false;
                }
                if is_numeric_key(k)
                    && let Some(p) = numeric_prefix(v)
                {
                    self.ev.note_token(p);
                }
            }
            return;
        }
        if t.contains(',') {
            for seg in t.split(';') {
                if seg.contains(':') {
                    continue;
                }
                let mut ws = seg.split_whitespace();
                if let (Some(w0), Some(w1), None) = (ws.next(), ws.next(), ws.next()) {
                    self.ev.note_token(w0);
                    self.ev.note_token(w1);
                }
            }
        }
    }

    pub(super) fn finish(mut self) -> CommaEvidence {
        if !self.line.is_empty() || self.skipping {
            self.end_line();
        }
        self.ev
    }
}

pub(super) fn scan_comma_evidence(fmt: Format, data: &[u8]) -> CommaEvidence {
    let mut sc = CommaScanner::new(fmt);
    sc.push(data);
    sc.finish()
}
