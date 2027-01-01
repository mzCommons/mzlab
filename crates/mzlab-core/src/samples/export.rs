//! `export`: the metadata table of a `samples/1` as the site, the app and `sample export` write it (TSV by default): the mzmine names first
//! (`filename`, `sample_type`, ...), then every other field some file holds, then the free columns. `sample import` reads it back with nothing lost:
//! the `#` line declares the free columns (type, unit, category values) and an unchanged table changes nothing.

use super::csv::{fixed, free_cell, provenance_cell, quote, sep_of};
use super::import::{column_of, reserved, COLUMNS_LINE, FREE};
use super::{table_from_value, Column, Sample, Table};
use crate::error::{Error, Result};
use crate::json::{parse, Out};

/// The columns every table has.
const BASE: [&str; 8] = [
    "filename",
    "sample_type",
    "time",
    "time_unit",
    "concentration",
    "concentration_unit",
    "replicate",
    "time_confirmed",
];

/// The other fields, written when some file holds them.
const OTHER: [&str; 26] = [
    "sha256",
    "sub_sample",
    "sample_id",
    "polarity",
    "matrix",
    "batch",
    "acquired",
    "group",
    "blank_kind",
    "series",
    "reinjection",
    "injection_order",
    "istd",
    "note",
    "compound",
    "phase",
    "reactor",
    "adsorption_time",
    "adsorption_time_unit",
    "irradiation_time",
    "irradiation_time_unit",
    "channel_id",
    "condition_id",
    "experiment_id",
    "injection_id",
    "phase_id",
];

/// The value of one column, as text; empty when the file does not hold it.
fn value(c: &Sample, column: &str) -> String {
    let clock = |t: Option<f64>| t.map_or_else(String::new, |t| format!("{t}"));
    let timed = c.time.is_some();
    match column {
        "filename" => fixed(c, "file"),
        "sample_type" if c.kind == "std" => "standard".into(),
        "sample_type" => c.kind.clone(),
        "time_unit" if !timed => String::new(),
        "time_confirmed" if !timed => String::new(),
        "time_confirmed" if c.time_confirmed => "yes".into(),
        "time_confirmed" => "no".into(),
        "reinjection" | "istd" => Some(fixed(c, column))
            .filter(|v| v != "false")
            .unwrap_or_default(),
        // writing a phase confirms it, so an unconfirmed proposal is not written
        "phase" if !c.phase_confirmed => String::new(),
        "phase" => c.phase.clone(),
        "reactor" => c.reactor_id.clone(),
        "adsorption_time" => clock(c.adsorption_time),
        "adsorption_time_unit" if c.adsorption_time.is_none() => String::new(),
        "adsorption_time_unit" => c.adsorption_time_unit.clone(),
        "irradiation_time" => clock(c.irradiation_time),
        "irradiation_time_unit" if c.irradiation_time.is_none() => String::new(),
        "irradiation_time_unit" => c.irradiation_time_unit.clone(),
        "channel_id" => c.channel_id.clone(),
        "condition_id" => c.condition_id.clone(),
        "experiment_id" => c.experiment_id.clone(),
        "injection_id" => c.injection_id.clone(),
        "phase_id" => c.phase_id.clone(),
        name => fixed(c, name),
    }
}

/// Whether the text of `column` is free text, which a spreadsheet must not run as a formula.
fn is_text(column: &str) -> bool {
    !matches!(
        column,
        "sha256"
            | "polarity"
            | "time"
            | "concentration"
            | "replicate"
            | "injection_order"
            | "adsorption_time"
            | "irradiation_time"
    )
}

fn cell(c: &Sample, column: &str, sep: char) -> String {
    let v = value(c, column);
    match is_text(column) {
        true => quote(&crate::csv_safe::text_cell(&v), sep, false),
        false => quote(&v, sep, false),
    }
}

/// The line that declares the free columns, empty without any.
fn declaration(t: &Table) -> String {
    if t.columns.is_empty() {
        return String::new();
    }
    let mut columns: Vec<_> = t.columns.iter().collect();
    crate::sortc::slice_by(&mut columns, |a, b| a.name.cmp(&b.name));
    let mut j = Out::default();
    j.raw(COLUMNS_LINE).raw("[");
    for (i, c) in columns.into_iter().enumerate() {
        j.raw(if i > 0 { "," } else { "" });
        super::json3::column(&mut j, c);
    }
    j.raw("]\n");
    j.0
}

/// The header of a free column, one `import` can only read as that column: `name (unit)` or the name, else `extra:name`,
/// which always means the column `name`. A name some field is read from is always written that way.
fn heading(t: &Table, c: &Column) -> String {
    if reserved(&c.name) || c.name.starts_with(FREE) {
        return format!("{FREE}{}", c.name);
    }
    let with_unit = c.unit.as_ref().map(|u| format!("{} ({u})", c.name));
    let reads_back = |h: &String| !reserved(h) && column_of(t, h).is_some_and(|f| f.name == c.name);
    with_unit
        .filter(reads_back)
        .unwrap_or_else(|| c.name.clone())
}

/// The table of `t`, the files in the order given.
fn write(t: &Table, sep: char) -> String {
    let held = |column: &&str| t.samples.iter().any(|c| !value(c, column).is_empty());
    let fields: Vec<&str> = (BASE.into_iter())
        .chain(OTHER.into_iter().filter(held))
        .collect();
    let mut free: Vec<_> = t.columns.iter().collect();
    crate::sortc::slice_by(&mut free, |a, b| a.name.cmp(&b.name));
    let traced = t.samples.iter().any(|c| !c.provenance.is_empty());
    let sep_s = sep.to_string();
    let mut head: Vec<String> = fields.iter().map(|f| f.to_string()).collect();
    head.extend(free.iter().map(|c| quote(&heading(t, c), sep, false)));
    if traced {
        head.push("provenance".into());
    }
    let mut out = declaration(t) + &head.join(&sep_s) + "\n";
    for c in &t.samples {
        let mut cells: Vec<String> = fields.iter().map(|f| cell(c, f, sep)).collect();
        cells.extend(free.iter().map(|col| free_cell(c, &col.name, sep)));
        if traced {
            cells.push(provenance_cell(c, sep));
        }
        out.push_str(&cells.join(&sep_s));
        out.push('\n');
    }
    out
}

/// `{"samples": <samples/1>, "separator"?}` (tab when none) -> `{"text": "..."}`.
pub(super) fn route(input: &str) -> Result<String> {
    let v = parse(input.as_bytes())?;
    let doc = v
        .get("samples")
        .ok_or_else(|| Error::new("error.badRequest"))?;
    let text = write(&table_from_value(doc)?, sep_of(&v)?.unwrap_or('\t'));
    let mut j = Out::default();
    j.raw("{\"text\":").str(&text).raw("}");
    Ok(j.0)
}
