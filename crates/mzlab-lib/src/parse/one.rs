//! One MSP record at a time, read with the number style of its whole file: what the MSP editor (`mspedit`) needs to list and correct a record that an import would drop.

use super::lines::{split_key, starts_number};
use super::*;

/// How a file writes its numbers, known only after a look at all of it.
#[derive(Clone, Copy)]
pub(crate) struct Numbers(CommaMode);

impl Numbers {
    pub(crate) fn of(data: &[u8]) -> Numbers {
        Numbers(scan_comma_evidence(Format::Msp, data).resolve())
    }

    pub(crate) fn decimal_comma(self) -> bool {
        self.0 == CommaMode::Decimal
    }

    /// The number a field holds, as the import reads it.
    pub(crate) fn value(self, text: &str) -> Option<f64> {
        Some(parse_float_with(text, self.0).0).filter(|v| v.is_finite())
    }
}

/// What a line of an MSP record is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Line<'a> {
    Field { key: String, value: &'a str },
    Peaks,
    Other,
}

/// The kind of a line, by the rules of `Parser::msp`; `in_peaks` = a peak or `Num Peaks` came before it in the record.
pub(crate) fn line_of(l: &str, in_peaks: bool) -> Line<'_> {
    let t = l.trim();
    // a key starts with a letter
    if starts_number(t) {
        return Line::Peaks;
    }
    match split_key(t, ':') {
        Some((k, v)) => Line::Field {
            key: key_of(k),
            value: v.trim(),
        },
        None if t.starts_with(char::is_alphabetic) || !in_peaks => Line::Other,
        None => Line::Peaks,
    }
}

/// The text of a file as UTF-8 lines (Windows-1252 where a line is not UTF-8), without the byte order mark.
pub(crate) fn lines_of(data: &[u8]) -> impl Iterator<Item = std::borrow::Cow<'_, str>> {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    data.split(|b| *b == b'\n')
        .map(|l| text::decode_line(l.strip_suffix(b"\r").unwrap_or(l)))
}

/// The spectrum of one record and the notes of the reader; `None` when an import would drop it.
pub(crate) fn spectrum_of(record: &str, numbers: Numbers) -> (Option<Spectrum>, Stats) {
    let mut found = None;
    let mut p = Parser::new(Format::Msp, |s| found = Some(s));
    p.forced_mode = Some(numbers.0);
    p.push(record.as_bytes());
    p.end();
    let st = p.stats;
    (found, st)
}
