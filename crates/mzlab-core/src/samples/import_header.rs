//! The first row of a metadata table (`sample import`): what each column is, what is logged as not used, and which headers are refused because two name one field.

use std::collections::BTreeSet;

use super::out::obj;
use super::{phase, rest, role_of, study, web};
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

/// What the headers read so far: the targets taken, the free columns of the file and one line of the report for each header.
struct Taken<'a> {
    targets: Targets,
    columns: Vec<(usize, Column)>,
    mappings: &'a mut Vec<String>,
    log: &'a mut Vec<String>,
}

impl<'a> Taken<'a> {
    fn new(mappings: &'a mut Vec<String>, log: &'a mut Vec<String>) -> Self {
        Taken {
            targets: Targets::default(),
            columns: Vec::new(),
            mappings,
            log,
        }
    }

    /// The column that says which file a row is.
    fn identity(&mut self, header: &str, name: &str) {
        self.mappings.push(mapping(header, name, "identity"));
    }

    fn field(&mut self, header: &str, name: &str) -> Result<()> {
        self.targets.claim(false, name, header)?;
        self.mappings.push(mapping(header, name, "field"));
        Ok(())
    }

    fn column(&mut self, header: &str, i: usize, column: Column) -> Result<()> {
        self.targets.claim(true, &column.name, header)?;
        self.mappings
            .push(mapping(header, &column.name, column.kind.name()));
        self.columns.push((i, column));
        Ok(())
    }

    /// A column that is not used: logged, never dropped without a word.
    fn ignored(&mut self, header: &str) {
        self.mappings.push(mapping(header, "", "ignored"));
        self.log.push(obj(&[
            ("what", "ignored_column".into()),
            ("row", "1".into()),
            ("file", String::new()),
            ("from", header.to_string()),
            ("to", String::new()),
        ]));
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

/// The free column of a label the site saved: the declared one, or a new one typed by its values. None for a column of the user's
/// own when new columns are not asked for. A label that states a unit is refused by a column in another one, or in none: nothing
/// is converted, and the number would be read in the column's unit.
fn web_column(
    table: &mut Table,
    recs: &[Cells],
    i: usize,
    to: &web::To,
    add: bool,
) -> Result<Option<Column>> {
    let (name, unit) = match to {
        web::To::Free(name, unit) => (*name, *unit),
        web::To::Own(name) if add => (name.as_str(), None),
        _ => return Ok(None),
    };
    if let Some(column) = table.column(name) {
        // the three ways to write a microlitre; the site's only label with a unit
        if unit.is_some() && !matches!(column.unit.as_deref(), Some("µL" | "μL" | "uL")) {
            return Err(bad(1, &recs[0][i].0));
        }
        return Ok(Some(column.clone()));
    }
    let mut column = new_column(name, recs, i);
    column.unit = unit.map(str::to_string);
    table.columns.push(column.clone());
    Ok(Some(column))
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
    fields: &mut [Option<&'static str>],
    add: bool,
    plain: bool,
    log: &mut Vec<String>,
    mappings: &mut Vec<String>,
) -> Result<Read> {
    let head = &recs[0];
    let at = |f: &str| fields.iter().position(|x| *x == Some(f));
    let identity = [at("file"), at("sha256"), at("sub_sample")];
    let named = [at("sample_id"), at("kind"), at("blank_kind"), at("group")];
    let mut clocks = phase::Columns::default();
    let mut studied = study::Columns::default();
    let mut rest = rest::Columns::default();
    let mut seen = BTreeSet::new();
    let mut taken = Taken::new(mappings, log);
    // a column an `extra:` header names is not also the one of the bare header, which is then the field
    let named_free: BTreeSet<&str> = (head.iter())
        .filter_map(|(h, _)| h.trim().strip_prefix(FREE))
        .collect();
    // where the labels of a table the site saved go (`import_web.rs`), found before the file adds columns
    let mut web = web::targets(head, table, plain, fields);
    for (i, (h, _)) in head.iter().enumerate() {
        if matches!(fields[i], Some("sha256" | "sub_sample" | "blank_kind"))
            && fields[..i].contains(&fields[i])
        {
            return Err(bad(1, h));
        }
        if h.trim().is_empty() || (fields[i].is_none() && !seen.insert(h.trim())) {
            return Err(bad(1, h));
        }
        if let Some(to) = web[i].take() {
            if let web::To::Field(field) = to {
                if let Some(field) = rest.take(i, field) {
                    taken.field(h, field)?;
                }
            } else if let Some(column) = web_column(table, recs, i, &to, add)? {
                taken.column(h, i, column)?;
            } else {
                taken.ignored(h);
            }
            continue;
        }
        if fields[i].is_none()
            && let Some(column) = column_of(table, h)
            && (h.trim().starts_with(FREE) || !named_free.contains(column.name.as_str()))
        {
            taken.column(h, i, column.clone())?;
            continue;
        }
        let clock = match fields[i] {
            None => clocks.take(i, h)?,
            Some(_) => None,
        };
        if let Some(field) = clock.or(studied.take(i, h)?) {
            taken.field(h, field)?;
            continue;
        }
        if identity.contains(&Some(i)) {
            taken.identity(h, fields[i].unwrap());
        } else if named.contains(&Some(i)) {
            taken.field(h, fields[i].unwrap())?;
        } else if let Some(field) = rest.take(i, h) {
            taken.field(h, field)?;
        } else if add && fields[i].is_none() {
            let column = new_column(h.trim(), recs, i);
            table.columns.push(column.clone());
            taken.column(h, i, column)?;
        } else {
            taken.ignored(h);
        }
    }
    Ok(Read {
        columns: taken.columns,
        clocks,
        studied,
        rest,
    })
}

/// Two role columns (`role` and `sample_type`, or a repeated one) must say the same in a row: a conflict writes nothing. A column the
/// user added to a table of the site (`import_web.rs`: a role header with no field) stays theirs, unless its word is a role and
/// another one than the role of the table.
pub(super) fn one_role(
    head: &Cells,
    row: &Cells,
    fields: &[Option<&'static str>],
    n: usize,
) -> Result<()> {
    let text = |i: usize| row.get(i).map_or("", |c| c.0.trim());
    let mut said = (0..fields.len())
        .filter(|&i| fields[i] == Some("kind") && !text(i).is_empty())
        .map(text);
    let first = said.next();
    if first.is_some_and(|first| said.any(|v| !v.eq_ignore_ascii_case(first))) {
        return Err(bad(n, "role"));
    }
    let Some(role) = fields.iter().position(|f| *f == Some("kind")) else {
        return Ok(());
    };
    let other = (0..head.len()).find(|&i| {
        fields[i].is_none()
            && field_of(&head[i].0) == Some("kind")
            && role_of(text(i)).is_some_and(|r| role_of(text(role)) != Some(r))
    });
    match other {
        Some(i) => {
            let names = format!("{} / {}", head[role].0.trim(), head[i].0.trim());
            Err(bad(n, &names))
        }
        None => Ok(()),
    }
}

fn mapping(header: &str, target: &str, usage: &str) -> String {
    obj(&[
        ("header", header.into()),
        ("target", target.into()),
        ("usage", usage.into()),
    ])
}
