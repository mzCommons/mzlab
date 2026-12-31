//! The study fields a metadata table may give (`sample import`), as the web export writes them: `sample_type`, `time` with `time_unit` (or `time_min`),
//! `concentration` with `concentration_unit`, `replicate`, `time_confirmed` and `series`. An empty cell keeps what the sample had.

use crate::error::Result;
use crate::samples::csv::{bad, flag, num};
use crate::samples::csv_fields::Cells;
use crate::samples::marks::{self, is_missing};
use crate::samples::{number_replicates, Sample, TIME_UNITS};

/// The fields a header can name, each with the columns that name it.
const HEADERS: [(&str, &[&str]); 7] = [
    ("time", &["time", "time_min"]),
    ("time_unit", &["time_unit"]),
    ("concentration", &["concentration"]),
    ("concentration_unit", &["concentration_unit"]),
    ("replicate", &["replicate"]),
    ("time_confirmed", &["time_confirmed"]),
    ("series", &["series"]),
];

/// Which column of the table holds each field of `HEADERS`, and whether the time is in minutes by its name.
#[derive(Default)]
pub(super) struct Columns {
    at: [Option<usize>; 7],
    minutes: bool,
}

impl Columns {
    /// Takes column `i` if its header names a field, and says which; two columns for one field are refused.
    pub(super) fn take(&mut self, i: usize, header: &str) -> Result<Option<&'static str>> {
        let word = crate::samples::csv::header_key(header);
        let Some(k) = HEADERS
            .iter()
            .position(|(_, names)| names.contains(&word.as_str()))
        else {
            return Ok(None);
        };
        if self.at[k].replace(i).is_some() {
            return Err(bad(1, header));
        }
        self.minutes |= word == "time_min";
        Ok(Some(HEADERS[k].0))
    }
}

/// What one row says; a field left empty is None.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Given {
    time: Option<(f64, String)>,
    concentration: Option<f64>,
    unit: Option<String>,
    replicate: Option<u32>,
    confirmed: Option<bool>,
    series: Option<String>,
    /// `time` and `concentration` the row states missing, with its word.
    missing: Vec<(&'static str, String)>,
    label: Option<String>,
}

impl Given {
    /// A replicate written as a label (`A`), which `samples/1` keeps in a free column.
    pub(super) fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// A concentration written without its unit: the sample keeps the unit it had, if any.
    pub(super) fn bare(&self) -> bool {
        self.concentration.is_some() && self.unit.is_none()
    }
}

fn text<'a>(row: &'a Cells, at: Option<usize>) -> &'a str {
    at.and_then(|i| row.get(i))
        .map_or("", |c| crate::csv_safe::strip_guard(c.0.trim()))
}

/// The time in its unit: minutes when none is written. A negative time is a dark's alone, which the validation of the table checks.
fn time(row: &Cells, columns: &Columns, n: usize) -> Result<Option<(f64, String)>> {
    // `sample table --text` writes `-` for a sample with no time: it is missing, not an error
    let value = Some(text(row, columns.at[0]))
        .filter(|v| *v != "-" && !is_missing(v))
        .unwrap_or_default();
    let unit = text(row, columns.at[1]).to_lowercase();
    if value.is_empty() {
        return Ok(None);
    }
    let value = num(value).ok_or_else(|| bad(n, "time"))?;
    let unit = match unit.as_str() {
        "" => "min".to_string(),
        u if TIME_UNITS.contains(&u) && (!columns.minutes || u == "min") => unit.clone(),
        _ => return Err(bad(n, "time_unit")),
    };
    Ok(Some((value, unit)))
}

pub(super) fn read(row: &Cells, columns: &Columns, n: usize) -> Result<Given> {
    let filled = |k: usize| Some(text(row, columns.at[k])).filter(|s| !s.is_empty());
    let missing: Vec<(&'static str, String)> = [(0, "time"), (2, "concentration")]
        .into_iter()
        .filter_map(|(k, field)| {
            let word = filled(k).filter(|v| is_missing(v))?;
            Some((field, word.to_string()))
        })
        .collect();
    let concentration = filled(2)
        .filter(|v| !is_missing(v))
        .map(|v| num(v).ok_or_else(|| bad(n, "concentration")))
        .transpose()?;
    // digits are the number of the replicate, any other text is the label of a group
    let digits = |v: &str| v.bytes().all(|b| b.is_ascii_digit());
    let replicate = filled(4)
        .filter(|v| digits(v))
        .map(|v| {
            v.parse::<u32>()
                .ok()
                .filter(|&r| r >= 1)
                .ok_or_else(|| bad(n, "replicate"))
        })
        .transpose()?;
    let confirmed = filled(5)
        .map(|v| flag(v).ok_or_else(|| bad(n, "time_confirmed")))
        .transpose()?;
    Ok(Given {
        time: time(row, columns, n)?,
        concentration,
        unit: filled(3).map(String::from),
        replicate,
        confirmed,
        series: filled(6).map(String::from),
        missing,
        label: filled(4).filter(|v| !digits(v)).map(String::from),
    })
}

/// Lays the row over the sample; `change` is told each value before and after. A time written in the table is confirmed unless the row says `no`.
pub(super) fn apply(s: &mut Sample, g: &Given, change: &mut dyn FnMut(&str, &str, &str)) {
    let show = |v: Option<f64>| v.map_or_else(String::new, |v| v.to_string());
    if let Some((t, unit)) = &g.time {
        let before = s
            .time
            .map_or_else(String::new, |t| format!("{t} {}", s.time_unit));
        change("time", &before, &format!("{t} {unit}"));
        marks::remove(&mut s.missing, "time");
        s.set_time(Some(*t), unit);
    }
    for (field, word) in &g.missing {
        let before = match *field {
            "time" => s
                .time
                .map_or_else(String::new, |t| format!("{t} {}", s.time_unit)),
            _ => show(s.conc),
        };
        let before = marks::of(&s.missing, field).map_or(before, String::from);
        change(field, &before, word);
        s.mark_missing(field, word);
    }
    if let Some(series) = &g.series {
        change("series", &s.series, series);
        s.series = series.clone();
    }
    if let Some(c) = g.concentration {
        change("concentration", &show(s.conc), &show(Some(c)));
        marks::remove(&mut s.missing, "concentration");
        s.conc = Some(c);
    }
    if let Some(unit) = &g.unit {
        change("concentration_unit", s.unit.as_deref().unwrap_or(""), unit);
        s.unit = Some(unit.clone());
    }
    if let Some(r) = g.replicate {
        change("replicate", &s.replicate.to_string(), &r.to_string());
        s.replicate = r;
    }
    let stated = g.missing.iter().any(|(f, _)| *f == "time");
    if let Some(ok) = g
        .confirmed
        .filter(|_| !stated)
        .or(g.time.is_some().then_some(true))
    {
        change(
            "time_confirmed",
            &s.time_confirmed.to_string(),
            &ok.to_string(),
        );
        s.time_confirmed = ok;
    }
}

/// Numbers the replicates of the files whose row moved them to another time or concentration without saying a replicate.
pub(super) fn renumber(samples: &mut [Sample], rows: &[(usize, &Given)]) {
    let mut numbered = samples.to_vec();
    number_replicates(&mut numbered);
    for &(i, g) in rows {
        if g.replicate.is_none() && (g.time.is_some() || g.concentration.is_some()) {
            samples[i].replicate = numbered[i].replicate;
        }
    }
}

#[cfg(test)]
#[path = "import_study_tests.rs"]
mod tests;
