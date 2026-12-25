//! The text of `quant.calibrate@1`: the calibration curves the user imported (slope, intercept, linear range per compound, made in a spreadsheet) applied to the
//! areas of a feature table, as a long CSV of concentrations with a flag per cell. It never fits a line: the standards are not read. Bytes in, text out: `flow run`
//! (`mzlab-cli`) and the browser module `table` (`flow_quant`) both call it, so they write the same bytes.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_feat::samples::{self, KINDS};
use mzlab_feat::store::{origin_from_meta, read_table_from, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_NA};
use mzlab_feat::value_state::{cell_state, under_loq};

pub const DEFAULT_MZ_TOL: f64 = 0.5;
pub const DEFAULT_RT_TOL: f64 = 0.3;

struct Curve {
    name: String,
    mz: f64,
    rt: f64,
    slope: f64,
    intercept: f64,
    unit: String,
    lo: Option<f64>,
    hi: Option<f64>,
    dilution: f64,
}

pub(super) fn fields(line: &str, d: char) -> Vec<String> {
    fields_preserving(line, d, None)
}

/// The delimiter of a header line: `;`, else tab, else `,`, whichever it holds outside its quoted names (`,` when none).
pub(super) fn delimiter(head: &str) -> char {
    let (mut found, mut quoted, mut first) = ([false; 3], false, true);
    for c in head.chars() {
        let at = [';', '\t', ','].iter().position(|d| *d == c);
        // a quote opens a name only at its start
        if c == '"' && (quoted || first) {
            quoted = !quoted;
        } else if let (Some(k), false) = (at, quoted) {
            found[k] = true;
        }
        first = at.is_some() && !quoted;
    }
    match found {
        [true, ..] => ';',
        [_, true, _] => '\t',
        _ => ',',
    }
}

/// The sample column is a file identity. Only the record terminator is outside its value. The `'` that mzLab's own CSV puts before a name that
/// starts like a formula is taken off, else the name is not the one of the file.
pub(super) fn fields_preserving(line: &str, d: char, sample: Option<usize>) -> Vec<String> {
    let field = |s: &str, i| {
        let s = if Some(i) == sample { s } else { s.trim() };
        mzlab_core::csv_safe::strip_guard(s).to_string()
    };
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut it = line.trim_end_matches(['\r', '\n']).chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' if quoted || cur.is_empty() => quoted = !quoted,
            c if c == d && !quoted => {
                out.push(field(&cur, out.len()));
                cur.clear();
            }
            c => cur.push(c),
        }
    }
    out.push(field(&cur, out.len()));
    out
}

/// Positions of the columns of the curves file.
struct Cols {
    name: usize,
    mz: usize,
    rt: usize,
    slope: usize,
    intercept: usize,
    unit: Option<usize>,
    lo: Option<usize>,
    hi: Option<usize>,
    dilution: Option<usize>,
}

/// One curve from the fields of line `n`; `d` is the delimiter (a decimal comma is read when it is not `,`).
fn curve_row(f: &[String], d: char, n: usize, c: &Cols) -> Result<Curve> {
    let cell = |c: usize| f.get(c).map(String::as_str).unwrap_or("");
    let row = |what: &str| {
        Error::new("err.flow.quant.curveRow").with("detail", format!("line {n}: {what}"))
    };
    let num = |s: &str| -> Option<f64> {
        let s = if d == ',' {
            s.to_string()
        } else {
            s.replace(',', ".")
        };
        s.parse::<f64>().ok().filter(|v| v.is_finite())
    };
    let req = |c: usize, what: &str| num(cell(c)).ok_or_else(|| row(what));
    let opt = |c: Option<usize>, what: &str| match c.map(cell) {
        None | Some("") => Ok(None),
        Some(s) => num(s).map(Some).ok_or_else(|| row(what)),
    };
    let curve = Curve {
        name: cell(c.name).to_string(),
        mz: req(c.mz, "mz")?,
        rt: req(c.rt, "rt")?,
        slope: req(c.slope, "slope")?,
        intercept: req(c.intercept, "intercept")?,
        unit: c.unit.map(cell).unwrap_or("").to_string(),
        lo: opt(c.lo, "range_min")?,
        hi: opt(c.hi, "range_max")?,
        dilution: opt(c.dilution, "dilution")?.unwrap_or(1.0),
    };
    if curve.name.is_empty() {
        return Err(row("name"));
    }
    if curve.slope == 0.0 {
        return Err(row("slope is zero"));
    }
    if curve.dilution <= 0.0 {
        return Err(row("dilution"));
    }
    if matches!((curve.lo, curve.hi), (Some(a), Some(b)) if a > b) {
        return Err(row("range_min above range_max"));
    }
    Ok(curve)
}

/// The curves of the CSV; the delimiter is the one of the header (`;` and tab read a decimal comma, as a spreadsheet writes it). The columns come in any order;
/// `range_min`, `range_max`, `dilution` and `unit` may be empty.
fn parse_curves(bytes: &[u8]) -> Result<Vec<Curve>> {
    let text = mzlab_core::csv_safe::decoded(bytes);
    let text = mzlab_core::csv_safe::table_rows(&text);
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim_start_matches('\u{feff}')))
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'));
    let bad = |detail: String| Error::new("err.flow.quant.curves").with("detail", detail);
    let (_, head) = lines.next().ok_or_else(|| bad("empty file".into()))?;
    let d = delimiter(head);
    let names: Vec<String> = fields(head, d).iter().map(|h| h.to_lowercase()).collect();
    let col = |n: &str| names.iter().position(|h| h == n);
    let need = |n: &str| col(n).ok_or_else(|| bad(format!("no column {n}")));
    let cols = Cols {
        name: need("name")?,
        mz: need("mz")?,
        rt: need("rt")?,
        slope: need("slope")?,
        intercept: need("intercept")?,
        unit: col("unit"),
        lo: col("range_min"),
        hi: col("range_max"),
        dilution: col("dilution"),
    };
    let mut out: Vec<Curve> = Vec::new();
    for (n, line) in lines {
        let curve = curve_row(&fields(line, d), d, n, &cols)?;
        if out.iter().any(|c| c.name == curve.name) {
            return Err(Error::new("err.flow.quant.duplicate").with("name", curve.name));
        }
        out.push(curve);
    }
    if out.is_empty() {
        return Err(bad("no curve".into()));
    }
    Ok(out)
}

pub(super) fn param<'a>(params: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    params.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

pub(super) fn quoted(s: &str) -> String {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    if s.contains([',', ';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The row nearest to the curve inside both tolerances, the first one on a tie.
fn nearest_row(t: &Aligned, c: &Curve, mz_tol: f64, rt_tol: f64) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for row in 0..t.mz.len() {
        let (dm, dr) = ((t.mz[row] - c.mz).abs(), (t.rt[row] - c.rt).abs());
        if dm > mz_tol || dr > rt_tol {
            continue;
        }
        let d = dm / mz_tol.max(1e-9) + dr / rt_tol.max(1e-9);
        if best.is_none_or(|b| d < b.0) {
            best = Some((d, row));
        }
    }
    best.map(|b| b.1)
}

/// The flag of a concentration read from the curve (before the dilution).
fn flag_of(measured: f64, c: &Curve) -> &'static str {
    if measured < 0.0 {
        "negative"
    } else if c.lo.is_some_and(|lo| measured < lo) {
        "below_range"
    } else if c.hi.is_some_and(|hi| measured > hi) {
        "above_range"
    } else {
        "ok"
    }
}

/// The fields of one cell after the file name: `signal,concentration,unit,flag,state,row_sn`, and its flag. A cell without a peak (`absent`) or not measured
/// (`na`) has empty numbers; the S/N is the median of the row's detected peaks, empty when the table keeps no summary.
fn cell_line(
    t: &Aligned,
    row: usize,
    cell: usize,
    c: &Curve,
    by_height: bool,
) -> (String, &'static str) {
    let row_sn = (!t.meta.is_empty())
        .then(|| t.meta.get(row).q_snr)
        .filter(|v| v.is_finite())
        .map_or(String::new(), |v| format!("{v}"));
    let unit = quoted(&c.unit);
    let state = cell_state(t.state[cell], false);
    if t.state[cell] == CELL_ABSENT || t.state[cell] == CELL_NA {
        let flag = if t.state[cell] == CELL_NA {
            "not_applicable"
        } else {
            "not_detected"
        };
        return (format!(",,{unit},{flag},{state},{row_sn}"), flag);
    }
    let signal = if by_height {
        f64::from(t.height[cell])
    } else {
        t.area[cell]
    };
    let measured = (signal - c.intercept) / c.slope;
    let flag = flag_of(measured, c);
    // a negative concentration is under the lower end of the range too
    let state = under_loq(state, c.lo.is_some_and(|lo| measured < lo));
    (
        format!(
            "{signal},{:.6e},{unit},{flag},{state},{row_sn}",
            measured * c.dilution
        ),
        flag,
    )
}

/// The sample types to quantify, each one a type of `samples/1`.
fn kinds_of(params: &[(String, Value)]) -> Result<Vec<String>> {
    let kinds: Vec<String> = param(params, "kinds")
        .and_then(|v| v.str())
        .unwrap_or("sample")
        .split(',')
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    match kinds.iter().find(|k| !KINDS.contains(&k.as_str())) {
        Some(k) => Err(Error::new("err.flow.quant.kind").with("kind", k.clone())),
        None => Ok(kinds),
    }
}

/// The columns to quantify, in the order of the table, and whether every file of the table has a role.
fn quantified_columns<'a>(
    files: &'a [(String, String)],
    roles: &[samples::Sample],
    kinds: &[String],
) -> (Vec<(usize, &'a str)>, bool) {
    let cols = files
        .iter()
        .enumerate()
        .filter_map(|(i, (name, _))| {
            let role = roles.iter().find(|s| &s.file == name)?;
            kinds.contains(&role.kind).then_some((i, name.as_str()))
        })
        .collect();
    let listed = files
        .iter()
        .all(|(n, _)| roles.iter().any(|s| &s.file == n));
    (cols, listed)
}

/// The `warn.flow.quant.*` keys of the conditions met: no row for a curve, a row shared by two curves, a concentration out of its range, a negative one.
fn warn_keys(on: [bool; 4]) -> Vec<String> {
    let keys = [
        "warn.flow.quant.noRow",
        "warn.flow.quant.sharedRow",
        "warn.flow.quant.range",
        "warn.flow.quant.negative",
    ];
    keys.iter()
        .zip(on)
        .filter(|(_, on)| *on)
        .map(|(k, _)| k.to_string())
        .collect()
}

/// The CSV `compound,mz,rt,sample,signal,concentration,unit,flag,state,row_sn` and the warnings. `flag` is `ok`, `not_detected`, `not_applicable` (the file does not cover the row),
/// `below_range`, `above_range` or `negative`; the range is checked on the concentration read from the curve, the dilution factor is applied after it. `state` is the value state
/// of the number (`detected`, `forced`, `filled`, `below_loq`, `absent`, `na`: a file that does not cover the row has no number, never a NaN) and `row_sn`
/// the median S/N of the detected peaks of the row, empty when the table keeps no summary (the S/N of one cell is in the file's own features).
pub fn quant_text(
    params: &[(String, Value)],
    table: &[u8],
    curves: &[u8],
    samples: &[u8],
) -> Result<(String, Vec<String>)> {
    let curves = parse_curves(curves)?;
    let mz_tol = param(params, "mz_tol")
        .and_then(|v| v.f64())
        .unwrap_or(DEFAULT_MZ_TOL);
    let rt_tol = param(params, "rt_tol")
        .and_then(|v| v.f64())
        .unwrap_or(DEFAULT_RT_TOL);
    let by_height = param(params, "signal").and_then(|v| v.str()) == Some("height");
    let kinds = kinds_of(params)?;
    let (t, meta) = read_table_from(&mut Slice(table), table.len() as u64)?;
    let files = origin_from_meta(&meta).inputs;
    let roles = samples::from_json(samples)?;
    let mut warnings: Vec<String> = Vec::new();
    let (cols, listed) = quantified_columns(&files, &roles, &kinds);
    if !listed {
        warnings.push("warn.flow.quant.unlisted".into());
    }
    let mut out =
        String::from("compound,mz,rt,sample,signal,concentration,unit,flag,state,row_sn\n");
    let (mut no_row, mut shared, mut range, mut negative) = (false, false, false, false);
    let mut taken: Vec<usize> = Vec::new();
    for c in &curves {
        let best = nearest_row(&t, c, mz_tol, rt_tol);
        let Some(row) = best else {
            no_row = true;
            continue;
        };
        if taken.contains(&row) {
            shared = true;
        }
        taken.push(row);
        for &(file, name) in &cols {
            let cell = row * t.n_files + file;
            let head = format!(
                "{},{},{},{},",
                quoted(&c.name),
                t.mz[row],
                t.rt[row],
                quoted(name)
            );
            let (line, flag) = cell_line(&t, row, cell, c, by_height);
            out += &format!("{head}{line}\n");
            negative |= flag == "negative";
            range |= flag.ends_with("_range");
        }
    }
    warnings.extend(warn_keys([no_row, shared, range, negative]));
    Ok((out, warnings))
}

#[cfg(test)]
#[path = "sheet_forms_tests.rs"]
mod sheet_forms_tests;
