//! The targets table of `quant.targets`: a CSV (`,`, `;` or tab, header first, `#` and empty lines skipped) or JSON (an array of objects, or
//! `{"targets": [...]}`) with `id`, `mz`, `rt_min`, `rt_max` and optional `polarity` (+, -, empty = every scan) and `role` (`target`, `standard`,
//! `parent`: the last two are where `offset = auto` measures the m/z offset; `quantifier` and `qualifier` are the ions of one `compound`, the
//! optional column that names it, for the ion ratios of `ratio.rs`). `precursor` makes `mz` a product ion of that precursor (`precursor.rs`). A wrong row refuses the table with its source line (the line of
//! the CSV file, header included, or the 1-based item of the JSON list) and the reason.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use crate::lists::csv::{delimiter, split};

const PRECURSOR_KEYS: &[&str] = &["precursor", "precursor_mz", "q1"];

/// What a row is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Target,
    /// A standard or the parent: integrated like a target, and the ion `offset = auto` measures the offset on.
    Reference,
}

/// The part of a row in the ion ratio of its compound (`ratio.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ion {
    Quantifier,
    Qualifier,
}

/// One target: m/z and RT window in minutes; `polarity` none = the scans of every polarity.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    pub mz: f64,
    pub rt_min: f64,
    pub rt_max: f64,
    pub polarity: Option<i8>,
    pub role: Role,
    /// The compound the ion belongs to (empty: not said) and its part in the ion ratio.
    pub compound: String,
    pub ion: Option<Ion>,
    /// The precursor of a product ion: `mz` is then read only in the MS2 scans that selected it (PRM), whatever `ms_level` says.
    pub precursor: Option<f64>,
    /// Where the row is in the table: its line in the CSV file (1 = the first line), or its 1-based item in the JSON list.
    pub line: usize,
}

pub(super) fn bad(line: usize, detail: &str) -> Error {
    Error::new("err.quant.targets.table")
        .with("row", line.to_string())
        .with("detail", detail.to_string())
}

fn polarity(t: &str, line: usize) -> Result<Option<i8>> {
    match t.trim().to_lowercase().as_str() {
        "" => Ok(None),
        "+" | "pos" | "positive" | "1" | "+1" => Ok(Some(1)),
        "-" | "neg" | "negative" | "-1" => Ok(Some(-1)),
        _ => Err(bad(line, "bad_polarity")),
    }
}

fn role(t: &str, line: usize) -> Result<(Role, Option<Ion>)> {
    match t.trim().to_lowercase().as_str() {
        "" | "target" => Ok((Role::Target, None)),
        "quantifier" => Ok((Role::Target, Some(Ion::Quantifier))),
        "qualifier" => Ok((Role::Target, Some(Ion::Qualifier))),
        "standard" | "std" | "parent" | "reference" => Ok((Role::Reference, None)),
        _ => Err(bad(line, "bad_role")),
    }
}

/// One row from its cells (text), checked: a name without control characters (a line break would split a row of the table), a positive
/// m/z, 0 <= rt_min < rt_max.
fn row(cells: [&str; 8], line: usize) -> Result<Target> {
    let [id, mz, lo, hi, pol, r, compound, precursor] = cells;
    let id = id.trim();
    if id.is_empty() {
        return Err(bad(line, "no_id"));
    }
    if id.chars().any(char::is_control) {
        return Err(bad(line, "bad_id"));
    }
    let num = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let mz = num(mz)
        .filter(|v| *v > 0.0)
        .ok_or_else(|| bad(line, "bad_mz"))?;
    let (lo, hi) = match (num(lo), num(hi)) {
        (Some(a), Some(b)) if a >= 0.0 && b > a => (a, b),
        (Some(a), Some(b)) if a >= 0.0 && b <= a => return Err(bad(line, "rt_order")),
        _ => return Err(bad(line, "bad_rt")),
    };
    let (role, ion) = role(r, line)?;
    let precursor = match precursor.trim() {
        "" => None,
        t => Some(
            num(t)
                .filter(|v| *v > 0.0)
                .ok_or_else(|| bad(line, "bad_precursor"))?,
        ),
    };
    Ok(Target {
        id: id.to_string(),
        mz,
        rt_min: lo,
        rt_max: hi,
        polarity: polarity(pol, line)?,
        role,
        compound: compound.trim().to_string(),
        ion,
        precursor,
        line,
    })
}

fn csv(text: &str) -> Result<Vec<Target>> {
    let text = mzlab_core::csv_safe::table_rows(text);
    let mut lines = mzlab_core::csv_safe::records(&text)
        .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let Some((hl, header)) = lines.next() else {
        return Err(Error::new("err.quant.targets.empty"));
    };
    let d = delimiter(header);
    let names: Vec<String> = split(header, d)
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let col = |k: &[&str]| names.iter().position(|n| k.contains(&n.as_str()));
    let need = |k: &[&str]| col(k).ok_or_else(|| bad(hl, &format!("no_column_{}", k[0])));
    let at = [
        Some(need(&["id", "name"])?),
        Some(need(&["mz", "m/z"])?),
        Some(need(&["rt_min"])?),
        Some(need(&["rt_max"])?),
        col(&["polarity"]),
        col(&["role"]),
        col(&["compound"]),
        col(PRECURSOR_KEYS),
    ];
    let mut out = Vec::new();
    for (line, l) in lines {
        let mut cells = split(l, d);
        // `;` or tab: the comma of a number is the decimal one (a spreadsheet in Italian or German)
        if d != ',' {
            for i in at[1..4].iter().chain(&at[7..]).flatten() {
                if let Some(c) = cells.get_mut(*i) {
                    *c = c.replace(',', ".");
                }
            }
        }
        let get = |k: usize| at[k].and_then(|i| cells.get(i)).map_or("", |s| s.as_str());
        let cells = [
            get(0),
            get(1),
            get(2),
            get(3),
            get(4),
            get(5),
            get(6),
            get(7),
        ];
        out.push(row(cells, line)?);
    }
    Ok(out)
}

fn cell(v: Option<&Value>) -> String {
    match v {
        Some(Value::Num(n)) => n.to_string(),
        Some(Value::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

fn json(text: &str) -> Result<Vec<Target>> {
    let v = mzlab_core::json::parse(text.as_bytes()).map_err(|_| bad(0, "bad_json"))?;
    let list = match &v {
        Value::Arr(a) => a.as_slice(),
        Value::Obj(_) => v.get("targets").map(Value::arr).unwrap_or(&[]),
        _ => return Err(bad(0, "bad_json")),
    };
    let mut out = Vec::new();
    for (k, o) in list.iter().enumerate() {
        let id = cell(o.get("id").or_else(|| o.get("name")));
        let c = |key: &str| cell(o.get(key));
        out.push(row(
            [
                &id,
                &c("mz"),
                &c("rt_min"),
                &c("rt_max"),
                &c("polarity"),
                &c("role"),
                &c("compound"),
                &cell(PRECURSOR_KEYS.iter().find_map(|key| o.get(key))),
            ],
            k + 1,
        )?);
    }
    Ok(out)
}

/// The targets of `bytes` (CSV or JSON, told by the first character), in their order; an id written twice is refused.
pub fn parse(bytes: &[u8]) -> Result<Vec<Target>> {
    let text = mzlab_core::csv_safe::decoded(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let first = text.trim_start().chars().next();
    let rows = match first {
        None => return Err(Error::new("err.quant.targets.empty")),
        Some('[') | Some('{') => json(text)?,
        _ => csv(text)?,
    };
    if rows.is_empty() {
        return Err(Error::new("err.quant.targets.empty"));
    }
    let mut seen = std::collections::HashSet::new();
    for r in &rows {
        if !seen.insert(r.id.as_str()) {
            return Err(bad(r.line, &format!("duplicate_id {}", r.id)));
        }
    }
    Ok(rows)
}
