//! The internal standards of `lipid_amounts`: a CSV that says which row of the table is a standard, its class, how much of it is there and which classes it serves.

use crate::lists::csv::{delimiter, split};
use mzlab_core::error::{Error, Result};
use mzlab_core::samples::{conc_factor, conc_in};

/// The standards file cannot be used; `detail` says where and why.
pub const ERR_STANDARDS: &str = "err.lipid.standards";

pub(super) fn bad(detail: impl Into<String>) -> Error {
    Error::new(ERR_STANDARDS).with("detail", detail.into())
}

/// One line of the file.
#[derive(Clone, Debug)]
pub(super) struct Standard {
    /// The id the other program gave to the row.
    pub id: String,
    pub class: String,
    /// The classes it is used for, its own when the file names none.
    pub used_for: Vec<String>,
    pub conc: f64,
    pub unit: String,
    /// (area per concentration of a lipid) / (area per concentration of the standard).
    pub response: f64,
    pub dilution: f64,
    /// Relative standard uncertainty of `conc` and `response` together, percent, as the user states it.
    pub rsd: Option<f64>,
    /// The one sample the line is about, empty for all.
    pub sample: String,
}

impl Standard {
    pub fn own(&self, class: &str) -> bool {
        self.class == class
    }
}

/// A unit mzLab can convert: without it a sum of concentrations means nothing.
pub(super) fn known(unit: &str) -> bool {
    conc_factor(unit).is_some() || conc_in(1.0, unit, "nM").is_some()
}

const NEEDED: [&str; 4] = ["id", "class", "conc", "unit"];
const COLUMNS: [&str; 9] = [
    "id",
    "class",
    "conc",
    "unit",
    "used_for",
    "response_factor",
    "dilution",
    "sample",
    "rsd",
];

/// `id,class,conc,unit[,used_for][,response_factor][,dilution][,sample][,rsd]`, in any order; other columns are ignored.
pub(super) fn read(bytes: &[u8]) -> Result<Vec<Standard>> {
    let text = mzlab_core::csv_safe::decoded(bytes);
    let text = mzlab_core::csv_safe::table_rows(&text);
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    let (_, first) = lines.next().ok_or_else(|| bad("the file is empty"))?;
    let d = delimiter(first);
    let head: Vec<String> = split(first, d).iter().map(|h| h.to_lowercase()).collect();
    let at = COLUMNS.map(|c| head.iter().position(|h| h == c));
    if let Some(k) = (0..NEEDED.len()).find(|&k| at[k].is_none()) {
        return Err(bad(format!("no column {}", NEEDED[k])));
    }
    let mut out: Vec<Standard> = Vec::new();
    for (n, line) in lines {
        let cells = split(line, d);
        let cell = |k: usize| at[k].and_then(|i| cells.get(i)).map_or("", String::as_str);
        let wrong = |k: usize| bad(format!("line {}, {}: \"{}\"", n + 1, COLUMNS[k], cell(k)));
        let number = |k: usize| {
            let v = if d == ',' {
                cell(k).to_string()
            } else {
                cell(k).replace(',', ".")
            };
            match v.parse::<f64>() {
                Ok(v) if v.is_finite() && v > 0.0 => Ok(v),
                _ => Err(wrong(k)),
            }
        };
        let or_one = |k: usize| {
            if cell(k).is_empty() {
                Ok(1.0)
            } else {
                number(k)
            }
        };
        if let Some(k) = [0, 1, 3].into_iter().find(|&k| cell(k).is_empty()) {
            return Err(wrong(k));
        }
        let mut used_for: Vec<String> = cell(4)
            .split(|c: char| c == '|' || c.is_whitespace())
            .filter(|c| !c.is_empty())
            .map(String::from)
            .collect();
        if used_for.is_empty() {
            used_for.push(cell(1).into());
        }
        let s = Standard {
            id: cell(0).into(),
            class: cell(1).into(),
            used_for,
            conc: number(2)?,
            unit: cell(3).into(),
            response: or_one(5)?,
            dilution: or_one(6)?,
            sample: super::strip_mzml(cell(7)),
            rsd: (!cell(8).is_empty()).then(|| number(8)).transpose()?,
        };
        // Two standards for one class of one sample would leave the choice to the order of the lines.
        if let Some(c) = s.used_for.iter().find(|c| {
            out.iter()
                .any(|o| o.sample == s.sample && o.used_for.contains(c))
        }) {
            return Err(bad(format!("line {}: a second standard for {c}", n + 1)));
        }
        out.push(s);
    }
    if out.is_empty() {
        return Err(bad("no standard in the file"));
    }
    Ok(out)
}
