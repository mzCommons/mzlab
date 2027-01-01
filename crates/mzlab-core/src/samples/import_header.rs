//! The first row of a metadata table (`sample import`): what each column is, what is logged as not used, and which headers are refused because two name one field.

use std::collections::BTreeSet;

use super::out::obj;
use super::{phase, rest, study};
use crate::error::Result;
use crate::samples::columns::infer;
use crate::samples::csv::{bad, field_of};
use crate::samples::csv_fields::Cells;
use crate::samples::{Column, Table};

/// The columns of the table that are read besides the names of `field_of`.
pub(super) struct Read {
    pub(super) columns: Vec<(usize, Column)>,
    pub(super) clocks: phase::Columns,
    pub(super) studied: study::Columns,
    pub(super) rest: rest::Columns,
}

/// What the headers write, each once: `temp` and `temp (K)`, or `concentration` and `dose`, are refused, as the second would win without a word.
#[derive(Default)]
struct Targets(BTreeSet<(bool, String)>);

impl Targets {
    /// `column`: a free column, else a field of the sample.
    fn claim(&mut self, column: bool, name: &str, header: &str) -> Result<()> {
        let name = if !column && name == "dose" {
            "concentration"
        } else {
            name
        };
        let new = self.0.insert((column, name.to_string()));
        new.then_some(()).ok_or_else(|| bad(1, header))
    }
}

/// `extra:name` is always the free column `name`, whatever that name is: `export` writes it so no free column is taken for a field.
pub(in crate::samples) const FREE: &str = "extra:";

/// Whether some reader takes `name` as the header of a field of the sample.
pub(in crate::samples) fn reserved(name: &str) -> bool {
    field_of(name).is_some()
        || !matches!(phase::Columns::default().take(0, name), Ok(None))
        || !matches!(study::Columns::default().take(0, name), Ok(None))
        || rest::Columns::default().take(0, name).is_some()
}

/// The declared column a header names: as `extra:name`, by its name, or as `name (unit)`.
pub(in crate::samples) fn column_of<'a>(table: &'a Table, header: &str) -> Option<&'a Column> {
    let h = header.trim();
    let free = h.strip_prefix(FREE).and_then(|n| table.column(n));
    free.or_else(|| table.column(h)).or_else(|| {
        table.columns.iter().find(|c| {
            c.unit.as_ref().is_some_and(|u| {
                h.strip_prefix(c.name.as_str())
                    .is_some_and(|rest| rest == format!(" ({u})"))
            })
        })
    })
}

/// A new free column for an unknown header, typed by the values under it. The header is its name: no unit is read out of it.
fn new_column(name: &str, recs: &[Cells], i: usize) -> Column {
    let values: Vec<Option<&str>> = recs[1..]
        .iter()
        .map(|r| r.get(i).map(|c| crate::csv_safe::strip_guard(c.0.trim())))
        .collect();
    Column::new(name, infer(&values))
}

pub(super) fn read(
    table: &mut Table,
    recs: &[Cells],
    fields: &[Option<&'static str>],
    add: bool,
    log: &mut Vec<String>,
    mappings: &mut Vec<String>,
) -> Result<Read> {
    let head = &recs[0];
    let at = |f: &str| fields.iter().position(|x| *x == Some(f));
    let identity = [at("file"), at("sha256"), at("sub_sample")];
    let named = [at("sample_id"), at("kind"), at("blank_kind"), at("group")];
    let mut columns = Vec::new();
    let mut clocks = phase::Columns::default();
    let mut studied = study::Columns::default();
    let mut rest = rest::Columns::default();
    let mut seen = BTreeSet::new();
    let mut targets = Targets::default();
    // a column an `extra:` header names is not also the one of the bare header, which is then the field
    let named_free: BTreeSet<&str> = (head.iter())
        .filter_map(|(h, _)| h.trim().strip_prefix(FREE))
        .collect();
    for (i, (h, _)) in head.iter().enumerate() {
        if matches!(fields[i], Some("sha256" | "sub_sample" | "blank_kind"))
            && fields[..i].contains(&fields[i])
        {
            return Err(bad(1, h));
        }
        if h.trim().is_empty() || (fields[i].is_none() && !seen.insert(h.trim())) {
            return Err(bad(1, h));
        }
        if fields[i].is_none()
            && let Some(column) = column_of(table, h)
            && (h.trim().starts_with(FREE) || !named_free.contains(column.name.as_str()))
        {
            targets.claim(true, &column.name, h)?;
            mappings.push(mapping(h, &column.name, column.kind.name()));
            columns.push((i, column.clone()));
            continue;
        }
        let clock = match fields[i] {
            None => clocks.take(i, h)?,
            Some(_) => None,
        };
        if let Some(field) = clock.or(studied.take(i, h)?) {
            targets.claim(false, field, h)?;
            mappings.push(mapping(h, field, "field"));
            continue;
        }
        if identity.contains(&Some(i)) {
            mappings.push(mapping(h, fields[i].unwrap(), "identity"));
        } else if named.contains(&Some(i)) {
            targets.claim(false, fields[i].unwrap(), h)?;
            mappings.push(mapping(h, fields[i].unwrap(), "field"));
        } else if let Some(field) = rest.take(i, h) {
            targets.claim(false, field, h)?;
            mappings.push(mapping(h, field, "field"));
        } else if add && fields[i].is_none() {
            let column = new_column(h.trim(), recs, i);
            targets.claim(true, &column.name, h)?;
            mappings.push(mapping(h, &column.name, column.kind.name()));
            table.columns.push(column.clone());
            columns.push((i, column));
        } else {
            mappings.push(mapping(h, "", "ignored"));
            log.push(obj(&[
                ("what", "ignored_column".into()),
                ("row", "1".into()),
                ("file", String::new()),
                ("from", h.to_string()),
                ("to", String::new()),
            ]));
        }
    }
    Ok(Read {
        columns,
        clocks,
        studied,
        rest,
    })
}

/// Two role columns (`role` and `sample_type`, or a repeated one) must say the same in a row: a conflict writes nothing.
pub(super) fn one_role(row: &Cells, fields: &[Option<&'static str>], n: usize) -> Result<()> {
    let mut said = fields
        .iter()
        .zip(row)
        .filter(|(f, c)| **f == Some("kind") && !c.0.trim().is_empty())
        .map(|(_, c)| c.0.trim());
    match said.next() {
        Some(first) if said.any(|v| !v.eq_ignore_ascii_case(first)) => Err(bad(n, "role")),
        _ => Ok(()),
    }
}

fn mapping(header: &str, target: &str, usage: &str) -> String {
    obj(&[
        ("header", header.into()),
        ("target", target.into()),
        ("usage", usage.into()),
    ])
}
