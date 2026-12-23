//! The two text rules of `idxread::Scan::key` (the name of a scan type): the scan range at the end of a filter and the analyzer and polarity sign at its start.

/// `re.sub(r"\s*\[[^\]]*\]\s*$", "", f)`: the scan range in square brackets at the end of a filter.
pub(crate) fn strip_range(f: &str) -> &str {
    let t = f.trim_end();
    if t.ends_with(']')
        && let Some(p) = t.rfind('[')
        && !t[p + 1..t.len() - 1].contains(']')
    {
        return t[..p].trim_end();
    }
    f
}

/// `^(\w+)\s+([+-])\s` of the filter: the analyzer and the polarity sign.
pub(crate) fn key_prefix(f: &str) -> Option<(&str, char)> {
    let w = f.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    if w == 0 {
        return None;
    }
    let rest = &f[w..];
    let t = rest.trim_start();
    if t.len() == rest.len() {
        return None;
    }
    let sign = t.chars().next().filter(|c| *c == '+' || *c == '-')?;
    let after = &t[1..];
    if after.chars().next().is_some_and(char::is_whitespace) {
        Some((&f[..w], sign))
    } else {
        None
    }
}

/// The FAIMS compensation voltage a filter names (`cv=-45.00`), as written: a channel of its own, like a polarity.
pub(crate) fn faims_cv(f: &str) -> Option<&str> {
    let at = f.find("cv=")?;
    if at > 0 && !f[..at].ends_with(char::is_whitespace) {
        return None;
    }
    let v = f[at + 3..]
        .split(|c: char| c.is_whitespace() || c == ']')
        .next()?;
    (!v.is_empty() && v.parse::<f64>().is_ok()).then_some(v)
}

/// Scan number of a native id at `index`: the `scan=N` of the id, otherwise the position + 1 (the rule of `Scan::number`).
pub fn scan_number(native: &str, index: usize) -> i64 {
    if let Some(p) = native.find("scan=") {
        let d: String = native[p + 5..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(n) = d.parse() {
            return n;
        }
    }
    index as i64 + 1
}
