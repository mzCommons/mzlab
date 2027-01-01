//! The peaks a command takes from a file or `-`: one `mz intensity` pair per line (what `spectrum get --format csv` prints too), or the
//! `spectrum/1` document of `spectrum get`, so one command reads what the other wrote.

use mzlab_core::json::{parse, Value};

use crate::Outcome;

/// Characters of a wrong line shown in the message: a one-line JSON can be megabytes long.
const SHOWN: usize = 60;

pub(crate) type Peaks = Vec<(f64, f64)>;

/// The text of `path` (`-` = standard input).
pub(crate) fn text(path: &str) -> Result<String, Outcome> {
    let r = if path == "-" {
        std::io::read_to_string(crate::argv::stdin())
    } else {
        std::fs::read_to_string(path)
    };
    r.map_err(|e| Outcome::fail_error(&crate::error_text::file_error(path, e)))
}

/// The pairs of a spectrum document: `points`, or `mz` and `y` of one length. A UV spectrum has no m/z and is refused.
pub(crate) fn of_doc(doc: &Value) -> Option<Peaks> {
    if doc
        .get("x_unit")
        .and_then(Value::str)
        .is_some_and(|u| u != "m/z")
    {
        return None;
    }
    if let Some(Value::Arr(p)) = doc.get("points") {
        return p
            .iter()
            .map(|x| x.at(0)?.f64().zip(x.at(1)?.f64()))
            .collect();
    }
    let nums = |k: &str| match doc.get(k) {
        Some(Value::Arr(v)) => v.iter().map(Value::f64).collect::<Option<Vec<f64>>>(),
        _ => None,
    };
    let (mz, y) = (nums("mz")?, nums("y")?);
    (mz.len() == y.len()).then(|| mz.into_iter().zip(y).collect())
}

/// The analyzer a spectrum document names: `evidence.scan.analyzer` of `spectrum/1`.
pub(crate) fn analyzer(text: &str) -> Option<String> {
    let doc = parse(text.trim().as_bytes()).ok()?;
    let scan = doc.get("evidence")?.get("scan")?;
    Some(scan.get("analyzer")?.str()?.to_string())
}

/// The peaks of a JSON text, `None` when the text is not JSON at all (its first character says so).
pub(crate) fn of_json(text: &str) -> Option<Result<Peaks, Outcome>> {
    if !text.trim_start().starts_with(['{', '[']) {
        return None;
    }
    let peaks = parse(text.trim().as_bytes()).ok().and_then(|v| of_doc(&v));
    Some(peaks.ok_or_else(|| {
        Outcome::fail("this JSON is not a mass spectrum: it needs `points`, or `mz` and `y`")
            .with_hint("`mzlab-cli spectrum get FILE --scan N` writes one")
    }))
}

fn pair(line: &str) -> Option<(f64, f64)> {
    let mut it = line
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
        .filter(|t| !t.is_empty());
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

/// The peaks of `text`: a spectrum document, or `mz intensity` per line (a comma, semicolon, colon or tab also separates the two; `#` starts a
/// comment; the header `mz,intensity` is skipped).
pub(crate) fn peaks(text: &str) -> Result<Peaks, Outcome> {
    if let Some(p) = of_json(text) {
        return p;
    }
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "mz,intensity")
        .map(|l| {
            pair(l).ok_or_else(|| {
                let mut shown: String = l.chars().take(SHOWN).collect();
                if shown.len() < l.len() {
                    shown.push_str("...");
                }
                Outcome::fail(&format!("not an `mz intensity` pair: {shown}"))
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "peaks_in_tests.rs"]
mod tests;
