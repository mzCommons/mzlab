//! Numeric token parsing for library files (decimal commas and thousands grouping).
//! Disambiguates `1,234` / `250,123` using file-wide evidence; when undecided, keeps decimal reading and counts it.

use crate::spec::ScanRange;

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
        let t = tok.trim().trim_end_matches(',');
        match classify_comma_token(t) {
            TokenKind::Decimal => self.saw_dec = true,
            TokenKind::Thousands => self.saw_thou = true,
            TokenKind::Ambiguous => {
                if self.first_ambig.is_none() {
                    self.first_ambig = Some(t.to_string());
                }
            }
            TokenKind::EuDecimal | TokenKind::Plain | TokenKind::Invalid => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Plain,
    Decimal,
    EuDecimal,
    Thousands,
    Ambiguous,
    Invalid,
}

/// Whether a text writes its decimals with a comma: it has a comma between digits and no point at all (`300,1 5000`, `100,5 10,2`).
pub(super) fn decimal_comma(t: &[u8]) -> bool {
    !t.contains(&b'.')
        && t.windows(3)
            .any(|w| matches!(w, [a, b',', c] if a.is_ascii_digit() && c.is_ascii_digit()))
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
pub(super) fn find_number_c(s: &[u8], pos: &mut usize, comma: bool) -> Option<(usize, f64)> {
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
            TokenKind::EuDecimal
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
        TokenKind::EuDecimal if mode == CommaMode::Decimal => {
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
        // Without a clear decimal-comma token elsewhere in the file, keep main's reading (`1.234,5` -> `1.234`).
        TokenKind::EuDecimal => {
            let v = mant
                .split(',')
                .next()
                .and_then(|p| p.parse::<f64>().ok())
                .map_or(f64::NAN, |x| sign * x);
            return (v, false);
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

/// Leading numeric prefix slice (matching JS `parseFloat` boundaries plus internal commas).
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
    while let Some(&c) = b.get(i) {
        if c.is_ascii_digit()
            || c == b'.'
            || (c == b',' && b.get(i + 1).is_some_and(u8::is_ascii_digit))
        {
            i += 1;
        } else {
            break;
        }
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

/// Parses a clean 2-token comma-containing peak segment according to `mode`.
/// Returns `None` for anything ambiguous, decorated, or separator-only so `peaks_text` falls back to `main`'s reader.
pub(super) fn comma_peak_pair(
    seg: &str,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut super::Stats,
) -> Option<(f64, f64)> {
    if !seg.contains(',') {
        return None;
    }
    let mut ws = seg.split_whitespace();
    let (Some(w0), Some(w1), None) = (ws.next(), ws.next(), ws.next()) else {
        return None;
    };
    let (t0, t1) = (w0.trim_end_matches(','), w1.trim_end_matches(','));
    if !t0.contains(',') && !t1.contains(',') {
        return None;
    }
    let (k0, k1) = (classify_comma_token(t0), classify_comma_token(t1));
    if matches!(k0, TokenKind::Invalid) || matches!(k1, TokenKind::Invalid) {
        return None;
    }
    if mode != CommaMode::Decimal
        && (matches!(k0, TokenKind::EuDecimal) || matches!(k1, TokenKind::EuDecimal))
    {
        return None;
    }
    let (m, a0) = parse_float_token_with(t0, mode);
    let (i, a1) = parse_float_token_with(t1, mode);
    if !m.is_finite() || !i.is_finite() {
        return None;
    }
    for (tok, ambig) in [(t0, a0), (t1, a1)] {
        if ambig {
            ev.note_token(tok);
            stats.comma_ambig += 1;
        }
    }
    Some((m, i))
}

/// `ISOLATION_WINDOW=LO HI` and `SCAN_WINDOW=LO HI`, the m/z ranges the scan isolated and recorded; the Flow writes them, always with a point.
fn range(s: &str) -> Option<(f64, f64)> {
    let (lo, hi) = s.trim().split_once(' ')?;
    let (lo, hi) = (lo.parse::<f64>().ok()?, hi.trim().parse::<f64>().ok()?);
    (lo > 0.0 && hi > lo && hi.is_finite()).then_some((lo, hi))
}

/// The ranges a query states of its scan; `None` when it states none.
pub(super) fn scan_range(isolated: Option<&str>, recorded: Option<&str>) -> Option<ScanRange> {
    let r = ScanRange {
        isolated: isolated.and_then(range),
        recorded: recorded.and_then(range),
    };
    (r != ScanRange::default()).then_some(r)
}

/// Parses `70:12 71:5 ...` colon-separated peak segments; returns `(pairs, cut_mid_peak)`.
pub(super) fn colon_peaks(seg: &str) -> (Vec<(f64, f64)>, bool) {
    let mut out = Vec::new();
    let total = seg.split_whitespace().count();
    let mut half = false;
    for w in seg.split_whitespace() {
        if let Some((m, i)) = w
            .split_once(':')
            .and_then(|(m, i)| m.parse().ok().zip(i.parse().ok()))
        {
            out.push((m, i));
        } else {
            let head = w.split_once(':').map_or(w, |(m, _)| m);
            if !out.is_empty()
                && head.parse::<f64>().is_ok_and(f64::is_finite)
                && (w.contains(':') || total == out.len() + 1)
            {
                half = true;
            }
            break;
        }
    }
    (out, half)
}

/// True when a single-token segment like `150,2` is a cut decimal-comma m/z in a file with unambiguous decimal commas.
pub(super) fn is_cut_decimal_peak(seg: &str, mode: CommaMode, ev: &CommaEvidence) -> bool {
    let tok = seg.trim().trim_end_matches(')');
    seg.split_whitespace().count() == 1
        && !tok.contains('.')
        && mode == CommaMode::Decimal
        && ev.saw_dec
        && decimal_comma(tok.as_bytes())
        && parse_float_with(tok, mode).0.is_finite()
}
