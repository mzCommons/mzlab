//! Numeric token parsing for library files (decimal commas and thousands grouping).
//! Keeps ambiguous single-comma tokens (`1,234`) from silently shifting values by 1000x.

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
    // Out-of-range reads give 0, which matches none of the characters tested below.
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

/// Parses one numeric token with decimal comma or unambiguous thousands separators;
/// ambiguous single-comma forms (`1,234`, leading non-zero and 3 digits) return `NaN`.
pub(super) fn parse_float_token(s: &str) -> f64 {
    let t = s.trim();
    if !t.contains(',') {
        return t.parse().unwrap_or(f64::NAN);
    }
    let (sign, rest) = t
        .strip_prefix('-')
        .map_or_else(|| (1.0, t.strip_prefix('+').unwrap_or(t)), |r| (-1.0, r));
    let (mant, exp) = match rest.find(['e', 'E']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let norm = match (mant.rfind(','), mant.rfind('.')) {
        (Some(c), Some(d)) if d > c && thousands_grouped(&mant[..d], ',') => {
            format!("{}{}", mant[..d].replace(',', ""), &mant[d..])
        }
        (Some(c), Some(d)) if c > d && thousands_grouped(&mant[..c], '.') => {
            format!("{}.{}", mant[..c].replace('.', ""), &mant[c + 1..])
        }
        (Some(_), Some(_)) => return f64::NAN,
        (Some(_), None) if mant.matches(',').count() > 1 => {
            if !thousands_grouped(mant, ',') {
                return f64::NAN;
            }
            mant.replace(',', "")
        }
        (Some(_), None) if exp.is_empty() && thousands_grouped(mant, ',') => return f64::NAN,
        (Some(c), None) => format!("{}.{}", &mant[..c], &mant[c + 1..]),
        (None, _) => mant.to_string(),
    };
    format!("{norm}{exp}")
        .parse::<f64>()
        .map_or(f64::NAN, |v| sign * v)
}

/// Leading numeric prefix parsed like JS `parseFloat`, handling thousands/decimal commas safely.
pub(super) fn parse_float(s: &str) -> f64 {
    let t = s.trim_start();
    let b = t.as_bytes();
    if !b
        .first()
        .is_some_and(|c| matches!(c, b'+' | b'-' | b'.' | b',' | b'0'..=b'9'))
    {
        return f64::NAN;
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
    t.get(..i).map_or(f64::NAN, parse_float_token)
}
