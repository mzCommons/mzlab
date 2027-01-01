//! The fields of `samples/1` a metadata table may give besides the names, roles and study times (`sample import`): every one `sample export` writes, so the
//! table goes back into the files without loss. An empty cell keeps what the sample had; a `provenance` cell replaces the record of the sample.

use crate::error::Result;
use crate::samples::csv::{bad, fixed, put};
use crate::samples::csv_fields::Cells;
use crate::samples::{marks, Sample};

/// The fields, each with the headers that name it.
const HEADERS: [(&str, &[&str]); 16] = [
    ("polarity", &["polarity"]),
    ("matrix", &["matrix"]),
    ("batch", &["batch"]),
    ("acquired", &["acquired"]),
    ("reinjection", &["reinjection"]),
    ("injection_order", &["injection_order", "order"]),
    ("istd", &["istd"]),
    ("note", &["note"]),
    ("compound", &["compound"]),
    ("dose", &["dose"]),
    ("channel_id", &["channel_id"]),
    ("condition_id", &["condition_id"]),
    ("experiment_id", &["experiment_id"]),
    ("injection_id", &["injection_id"]),
    ("phase_id", &["phase_id"]),
    ("provenance", &["provenance"]),
];

/// Which column of the table holds each field of `HEADERS`.
#[derive(Default)]
pub(super) struct Columns {
    at: [Option<usize>; 16],
}

impl Columns {
    /// Takes column `i` if its header names a field and no earlier column did, and says which.
    pub(super) fn take(&mut self, i: usize, header: &str) -> Option<&'static str> {
        let word = crate::samples::csv::header_key(header);
        let k = HEADERS
            .iter()
            .position(|(_, names)| names.contains(&word.as_str()))?;
        if self.at[k].is_some() {
            return None;
        }
        self.at[k] = Some(i);
        Some(HEADERS[k].0)
    }
}

/// What one row says: the filled cells, checked, with the record of where its values come from.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Given {
    fields: Vec<(&'static str, String)>,
    pub(super) provenance: Option<marks::Marks>,
}

/// The text of one field of `s` as a table writes it.
fn show(s: &Sample, field: &str) -> String {
    match field {
        "channel_id" => s.channel_id.clone(),
        "condition_id" => s.condition_id.clone(),
        "experiment_id" => s.experiment_id.clone(),
        "injection_id" => s.injection_id.clone(),
        "phase_id" => s.phase_id.clone(),
        "dose" => fixed(s, "concentration"),
        name => fixed(s, name),
    }
}

/// Gives `s` one field; false when the value is not one the field takes.
fn set(s: &mut Sample, field: &str, value: &str) -> bool {
    let text = match field {
        "channel_id" => &mut s.channel_id,
        "condition_id" => &mut s.condition_id,
        "experiment_id" => &mut s.experiment_id,
        "injection_id" => &mut s.injection_id,
        "phase_id" => &mut s.phase_id,
        name => return put(s, name, value),
    };
    *text = value.to_string();
    true
}

pub(super) fn read(row: &Cells, columns: &Columns, n: usize) -> Result<Given> {
    let mut given = Given::default();
    for (k, (field, _)) in HEADERS.iter().enumerate() {
        let Some((raw, quoted)) = columns.at[k].and_then(|i| row.get(i)) else {
            continue;
        };
        let raw = if *quoted { raw } else { raw.trim() };
        let value = crate::csv_safe::strip_guard(raw);
        if value.is_empty() {
            continue;
        }
        if *field == "provenance" {
            given.provenance = Some(marks::from_cell(value).map_err(|_| bad(n, field))?);
        } else if set(&mut Sample::new("", "", 0), field, value) {
            given.fields.push((field, value.to_string()));
        } else {
            return Err(bad(n, field));
        }
    }
    Ok(given)
}

/// Lays the row over the sample; `change` is told each value before and after.
pub(super) fn apply(s: &mut Sample, g: &Given, change: &mut dyn FnMut(&str, &str, &str)) {
    for (field, value) in &g.fields {
        let before = show(s, field);
        set(s, field, value);
        let name = if *field == "dose" {
            "concentration"
        } else {
            field
        };
        change(name, &before, &show(s, field));
    }
}
