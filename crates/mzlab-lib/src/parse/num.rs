//! Numeric token parsing for library files (decimal commas and thousands grouping).
//! Disambiguates `1,234` / `250,123` using file-wide evidence; when undecided, keeps decimal reading and counts it.

use super::Format;

/// File-wide interpretation of an ambiguous single-comma token (`1,234`, `250,123`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CommaMode {
    Decimal,
    Thousands,
    Mixed,
    #[default]
    Undecided,
}

/// Evidence collected across a library file (or stream so far) for comma usage.
#[derive(Debug, Clone, Default)]
pub(super) struct CommaEvidence {
    pub(super) saw_dec: bool,
    pub(super) saw_thou: bool,
    pub(super) first_ambig: Option<String>,
}

impl CommaEvidence {
    pub(super) fn resolve(&self) -> CommaMode {
        match (self.saw_dec, self.saw_thou) {
            (true, false) => CommaMode::Decimal,
            (false, true) => CommaMode::Thousands,
            (true, true) => CommaMode::Mixed,
            (false, false) => CommaMode::Undecided,
        }
    }

    pub(super) fn note_token(&mut self, tok: &str) {
        match classify_comma_token(tok) {
            TokenKind::Decimal => self.saw_dec = true,
            TokenKind::Thousands => self.saw_thou = true,
            TokenKind::Ambiguous => {
                if self.first_ambig.is_none() {
                    self.first_ambig = Some(tok.trim().to_string());
                }
            }
            TokenKind::Plain | TokenKind::Invalid => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Plain,
    Decimal,
    Thousands,
    Ambiguous,
    Invalid,
}

/// The next number (the JS regex `[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?`) at or after `*pos`.
pub(super) fn next_number(s: &[u8], pos: &mut usize) -> Option<f64> {
    find_number(s, pos).map(|(_, v)| v)
}

/// Like `next_number`, also giving the start of the match.
pub(super) fn find_number(s: &[u8], pos: &mut usize) -> Option<(usize, f64)> {
    find_number_c(s, pos, false)
}

/// `find_number`; with `comma` a «,» counts as the decimal point (the text is read as if every comma were a point).
fn find_number_c(s: &[u8], pos: &mut usize, comma: bool) -> Option<(usize, f64)> {
    let at = |k: usize| match s.get(k).copied().unwrap_or(0) {
        b',' if comma => b'.',
        c => c,
    };
    let n = s.len();
    let mut i = *pos;
    while i < n {
        let start = i;
        let mut j = i;
        if at(j) == b'+' || at(j) == b'-' {
            j += 1;
        }
        let d0 = j;
        while at(j).is_ascii_digit() {
            j += 1;
        }
        let mut ok = j > d0;
        if ok {
            if at(j) == b'.' {
                j += 1;
                while at(j).is_ascii_digit() {
                    j += 1;
                }
            }
        } else if at(j) == b'.' && at(j + 1).is_ascii_digit() {
            j += 1;
            while at(j).is_ascii_digit() {
                j += 1;
            }
            ok = true;
        }
        if ok {
            if at(j) == b'e' || at(j) == b'E' {
                let mut k = j + 1;
                if at(k) == b'+' || at(k) == b'-' {
                    k += 1;
                }
                let e0 = k;
                while at(k).is_ascii_digit() {
                    k += 1;
                }
                if k > e0 {
                    j = k;
                }
            }
            *pos = j;
            let text = s.get(start..j).and_then(|b| std::str::from_utf8(b).ok());
            return match text {
                Some(t) if comma && t.contains(',') => t.replace(',', ".").parse().ok(),
                Some(t) => t.parse().ok(),
                None => None,
            }
            .map(|v| (start, v));
        }
        i += 1;
    }
    None
}

/// True when `int_part` is strictly grouped by thousands with `sep` (`1,234`, `12,345,678`).
fn thousands_grouped(int_part: &str, sep: char) -> bool {
    let mut parts = int_part.split(sep);
    let Some(first) = parts.next() else {
        return false;
    };
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty()
        && (1..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_digit())
        && !first.starts_with('0')
        && rest
            .iter()
            .all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn split_sign_exp(s: &str) -> (f64, &str, &str) {
    let (sign, rest) = s
        .strip_prefix('-')
        .map_or_else(|| (1.0, s.strip_prefix('+').unwrap_or(s)), |r| (-1.0, r));
    match rest.find(['e', 'E']) {
        Some(i) => (
            sign,
            rest.get(..i).unwrap_or(rest),
            rest.get(i..).unwrap_or(""),
        ),
        None => (sign, rest, ""),
    }
}

fn classify_comma_token(s: &str) -> TokenKind {
    let t = s.trim();
    if !t.contains(',') {
        return if t.parse::<f64>().is_ok() {
            TokenKind::Plain
        } else {
            TokenKind::Invalid
        };
    }
    let (_, mant, exp) = split_sign_exp(t);
    if !mant.bytes().all(|b| matches!(b, b'0'..=b'9' | b'.' | b',')) {
        return TokenKind::Invalid;
    }
    match (mant.rfind(','), mant.rfind('.')) {
        (Some(c), Some(d)) if d > c && mant.get(..d).is_some_and(|p| thousands_grouped(p, ',')) => {
            TokenKind::Thousands
        }
        (Some(c), Some(d)) if c > d && mant.get(..c).is_some_and(|p| thousands_grouped(p, '.')) => {
            TokenKind::Decimal
        }
        (Some(_), Some(_)) => TokenKind::Invalid,
        (Some(_), None) if mant.matches(',').count() > 1 => {
            if thousands_grouped(mant, ',') {
                TokenKind::Thousands
            } else {
                TokenKind::Invalid
            }
        }
        (Some(_), None) if exp.is_empty() && thousands_grouped(mant, ',') => TokenKind::Ambiguous,
        (Some(_), None) => TokenKind::Decimal,
        (None, _) => TokenKind::Plain,
    }
}

/// Parses one numeric token according to `mode`; returns `(value, was_ambiguous)`.
pub(super) fn parse_float_token_with(s: &str, mode: CommaMode) -> (f64, bool) {
    let t = s.trim();
    if !t.contains(',') {
        return (t.parse().unwrap_or(f64::NAN), false);
    }
    let (sign, mant, exp) = split_sign_exp(t);
    let kind = classify_comma_token(t);
    let (norm, ambig) = match kind {
        TokenKind::Thousands => match mant.rfind('.') {
            Some(d) => (
                format!(
                    "{}{}",
                    mant.get(..d).unwrap_or("").replace(',', ""),
                    mant.get(d..).unwrap_or("")
                ),
                false,
            ),
            None => (mant.replace(',', ""), false),
        },
        TokenKind::Decimal => {
            let Some(c) = mant.rfind(',') else {
                return (f64::NAN, false);
            };
            (
                format!(
                    "{}.{}",
                    mant.get(..c).unwrap_or("").replace('.', ""),
                    mant.get(c + 1..).unwrap_or("")
                ),
                false,
            )
        }
        TokenKind::Ambiguous => match mode {
            CommaMode::Thousands => (mant.replace(',', ""), false),
            CommaMode::Decimal => (mant.replace(',', "."), false),
            CommaMode::Undecided | CommaMode::Mixed => (mant.replace(',', "."), true),
        },
        TokenKind::Plain => (mant.to_string(), false),
        TokenKind::Invalid => return (f64::NAN, false),
    };
    let v = format!("{norm}{exp}")
        .parse::<f64>()
        .map_or(f64::NAN, |x| sign * x);
    (v, ambig)
}

/// Leading numeric prefix slice (matching JS `parseFloat` boundaries plus commas).
pub(super) fn numeric_prefix(s: &str) -> Option<&str> {
    let t = s.trim_start();
    let b = t.as_bytes();
    if !b
        .first()
        .is_some_and(|c| matches!(c, b'+' | b'-' | b'.' | b',' | b'0'..=b'9'))
    {
        return None;
    }
    let mut i = usize::from(b.first().is_some_and(|c| matches!(c, b'+' | b'-')));
    while b
        .get(i)
        .is_some_and(|c| matches!(c, b'0'..=b'9' | b'.' | b','))
    {
        i += 1;
    }
    if b.get(i).is_some_and(|c| matches!(c, b'e' | b'E')) {
        let mut k = i + 1;
        if b.get(k).is_some_and(|c| matches!(c, b'+' | b'-')) {
            k += 1;
        }
        let e0 = k;
        while b.get(k).is_some_and(u8::is_ascii_digit) {
            k += 1;
        }
        if k > e0 {
            i = k;
        }
    }
    t.get(..i)
}

/// Leading numeric prefix parsed according to `mode`; returns `(value, was_ambiguous)`.
pub(super) fn parse_float_with(s: &str, mode: CommaMode) -> (f64, bool) {
    match numeric_prefix(s) {
        Some(p) => parse_float_token_with(p, mode),
        None => (f64::NAN, false),
    }
}

/// Calls `parse_float_with` and records any ambiguous token into `ev` and `stats`.
pub(super) fn parse_float_noted(
    s: &str,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut super::Stats,
) -> f64 {
    let (v, ambig) = parse_float_with(s, mode);
    if ambig {
        if let Some(p) = numeric_prefix(s) {
            ev.note_token(p);
        }
        stats.comma_ambig += 1;
    }
    v
}

/// Parses a 2-token comma-containing peak segment, recording any ambiguous tokens.
/// Returns `None` when `seg` is not exactly two whitespace-separated tokens with a comma.
pub(super) fn comma_peak_pair(
    seg: &str,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut super::Stats,
) -> Option<Option<(f64, f64)>> {
    if !seg.contains(',') {
        return None;
    }
    let mut ws = seg.split_whitespace();
    let (Some(w0), Some(w1), None) = (ws.next(), ws.next(), ws.next()) else {
        return None;
    };
    let (m, a0) = parse_float_token_with(w0, mode);
    let (i, a1) = parse_float_token_with(w1, mode);
    for (tok, ambig) in [(w0, a0), (w1, a1)] {
        if ambig {
            ev.note_token(tok);
            stats.comma_ambig += 1;
        }
    }
    Some((m.is_finite() && i.is_finite()).then_some((m, i)))
}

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

/// Scans numeric fields and peak lines across a whole text library to establish file-wide comma evidence.
/// Names, titles, comments, and formulas are skipped so strings like `1,2-dichloroethane` never bias numbers.
pub(super) fn scan_comma_evidence(fmt: Format, data: &[u8]) -> CommaEvidence {
    let mut ev = CommaEvidence::default();
    if fmt == Format::Json {
        return ev;
    }
    let text = String::from_utf8_lossy(data);
    let mut in_peaks = false;
    for raw in text.lines() {
        let t = raw.trim().trim_start_matches('\u{feff}');
        if t.is_empty() {
            in_peaks = false;
            continue;
        }
        if fmt == Format::Mgf {
            if super::starts_with_ci(t, "BEGIN IONS") || super::starts_with_ci(t, "END IONS") {
                in_peaks = false;
                continue;
            }
            if !super::starts_number(t)
                && let Some((k, v)) = super::split_key(t, '=')
            {
                if is_numeric_key(k)
                    && let Some(first) = v.split_whitespace().next()
                    && let Some(p) = numeric_prefix(first)
                {
                    ev.note_token(p);
                }
                continue;
            }
        } else if fmt == Format::MassBank {
            if t == "//" {
                in_peaks = false;
                continue;
            }
            let key_line = !raw.starts_with([' ', '\t']) && super::split_key_mb(t).is_some();
            if key_line && let Some((k, v)) = super::split_key_mb(t) {
                in_peaks = k == "PK$PEAK";
                if let Some((sub, rest)) = v.trim().split_once(char::is_whitespace)
                    && is_numeric_key(sub)
                    && let Some(p) = numeric_prefix(rest)
                {
                    ev.note_token(p);
                }
                continue;
            }
            if !in_peaks {
                continue;
            }
        } else if !super::starts_number(t)
            && let Some((k, v)) = super::split_key(t, ':')
        {
            if k.eq_ignore_ascii_case("num peaks") || k.eq_ignore_ascii_case("numpeaks") {
                in_peaks = true;
            } else {
                if k.eq_ignore_ascii_case("name") {
                    in_peaks = false;
                }
                if is_numeric_key(k)
                    && let Some(p) = numeric_prefix(v)
                {
                    ev.note_token(p);
                }
            }
            continue;
        }
        // Peak line: inspect only 2-token comma segments (leave `100.5,20` alone).
        if t.contains(',') {
            for seg in t.split(';') {
                if seg.contains(':') {
                    continue;
                }
                let mut ws = seg.split_whitespace();
                if let (Some(w0), Some(w1), None) = (ws.next(), ws.next(), ws.next()) {
                    ev.note_token(w0);
                    ev.note_token(w1);
                }
            }
        }
    }
    ev
}
