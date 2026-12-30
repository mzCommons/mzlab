//! The sample sheet (`layer,column,sample_id` with `subject_id`, `group`, `time`, `batch`, `unit`) and the result tables: wide (one column per sample)
//! or long (`sample` and `value` columns). A column is used only when the sheet names it.

use super::bad;
use crate::import::{each_row, num, split_quoted};
use mzlab_core::error::Result;

/// One line of the sheet: what a column (or a `sample` value) of a table is.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub layer: String,
    pub column: String,
    pub sample: String,
    pub subject: String,
    pub group: String,
    pub time: String,
    pub batch: String,
    pub unit: String,
}

#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub rows: Vec<Row>,
    /// Lines with no sample_id: named, not used.
    pub unused: Vec<(String, String)>,
    pub sha256: String,
}

#[derive(Debug, Clone, Default)]
pub struct Feature {
    pub id: String,
    pub name: String,
    pub unit: String,
    /// The confidence the table states, as `column=value`, never merged into one score.
    pub confidence: String,
    /// One value per entry of `Table::columns`; `None` = no value, 0 = a measured zero.
    pub values: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub layer: String,
    pub sha256: String,
    /// The columns (or `sample` values) the sheet names and the table has.
    pub columns: Vec<String>,
    pub features: Vec<Feature>,
    pub long: bool,
    pub not_used: Vec<String>,
    pub absent: Vec<String>,
    /// Cells with a text that is no number: kept as missing and counted.
    pub unreadable: usize,
    /// Feature IDs met twice: the later ones get `#2`, `#3`.
    pub repeated: usize,
}

const IDS: [&str; 10] = [
    "feature",
    "feature_id",
    "row_uid",
    "row_id",
    "id",
    "lipid",
    "name",
    "protein",
    "metabolite",
    "compound",
];
const CONFIDENCE: [&str; 7] = [
    "level",
    "confidence",
    "score",
    "q_value",
    "qvalue",
    "probability",
    "result",
];

fn text<'a>(bytes: &'a [u8], name: &str) -> Result<&'a str> {
    std::str::from_utf8(bytes)
        .map(|t| t.strip_prefix('\u{feff}').unwrap_or(t))
        .map_err(|_| bad("err.study.table", format!("{name} is not UTF-8 text")))
}

fn delimiter(t: &str) -> u8 {
    let head = t.lines().next().unwrap_or("");
    if head.contains('\t') {
        b'\t'
    } else if split_quoted(head, b';').len() > split_quoted(head, b',').len() {
        b';'
    } else {
        b','
    }
}

/// The header and the rows of a delimited text.
pub(super) fn rows(bytes: &[u8], name: &str) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let t = text(bytes, name)?;
    let mut body = Vec::new();
    let head = each_row(
        t,
        delimiter(t),
        None,
        |h| Ok(h.to_vec()),
        |_, cells, _| {
            body.push(cells.to_vec());
            Ok(())
        },
    )
    .map_err(|_| bad("err.study.table", format!("{name} cannot be read")))?;
    let head = head.ok_or_else(|| bad("err.study.table", format!("{name} is empty")))?;
    Ok((head, body))
}

pub(super) fn find(head: &[String], name: &str) -> Option<usize> {
    head.iter().position(|h| h.eq_ignore_ascii_case(name))
}

fn at(row: &[String], i: Option<usize>) -> String {
    i.and_then(|i| row.get(i))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn read_sheet(bytes: &[u8]) -> Result<Sheet> {
    let (head, body) = rows(bytes, "the sample sheet")?;
    let col = |n: &str| find(&head, n);
    let (Some(layer), Some(column), Some(sample)) = (col("layer"), col("column"), col("sample_id"))
    else {
        return Err(bad(
            "err.study.sheet",
            "the sheet needs the columns layer, column and sample_id",
        ));
    };
    let more = ["subject_id", "group", "time", "batch", "unit"].map(col);
    let mut s = Sheet {
        sha256: mzlab_core::budget::sha256_hex(bytes),
        ..Sheet::default()
    };
    for r in &body {
        let row = Row {
            layer: at(r, Some(layer)),
            column: at(r, Some(column)),
            sample: at(r, Some(sample)),
            subject: at(r, more[0]),
            group: at(r, more[1]),
            time: at(r, more[2]),
            batch: at(r, more[3]),
            unit: at(r, more[4]),
        };
        if row.layer.is_empty() && row.column.is_empty() && row.sample.is_empty() {
            continue;
        }
        if row.layer.is_empty() || row.column.is_empty() {
            return Err(bad("err.study.sheet", "a line has no layer or no column"));
        }
        let twice = s
            .rows
            .iter()
            .any(|o| o.layer == row.layer && o.column == row.column);
        if twice {
            return Err(bad(
                "err.study.sheet",
                format!("{} of {} is listed twice", row.column, row.layer),
            ));
        }
        if row.sample.is_empty() {
            s.unused.push((row.layer, row.column));
        } else {
            s.rows.push(row);
        }
    }
    if s.rows.is_empty() {
        return Err(bad("err.study.sheet", "no line has a sample_id"));
    }
    Ok(s)
}

/// The unit a column name states (`table long` writes `FILE area_counts_s`).
fn unit_of(column: &str) -> &'static str {
    if column.ends_with(" area_counts_s") {
        "counts*s"
    } else {
        ""
    }
}

struct Reading {
    table: Table,
    seen: std::collections::HashMap<String, usize>,
}

impl Reading {
    fn value(&mut self, cell: &str) -> Option<f64> {
        let v = num(cell);
        let c = cell.trim();
        let missing = c.is_empty()
            || ["na", "nan", "null", "none", "-"]
                .iter()
                .any(|k| c.eq_ignore_ascii_case(k));
        if v.is_none() && !missing {
            self.table.unreadable += 1;
        }
        v
    }

    fn unique(&mut self, id: String) -> String {
        let n = self.seen.entry(id.clone()).or_insert(0);
        *n += 1;
        if *n == 1 {
            id
        } else {
            self.table.repeated += 1;
            format!("{id} #{n}")
        }
    }
}

fn confidence(head: &[String], row: &[String]) -> String {
    let parts: Vec<String> = CONFIDENCE
        .iter()
        .filter_map(|n| {
            let v = at(row, find(head, n));
            (!v.is_empty()).then(|| format!("{n}={v}"))
        })
        .collect();
    parts.join("; ")
}

/// A table of one layer (the file name), with the columns the sheet names for it.
pub fn read_table(name: &str, bytes: &[u8], sheet: &Sheet) -> Result<Table> {
    let (head, body) = rows(bytes, name)?;
    let named: Vec<&Row> = sheet.rows.iter().filter(|r| r.layer == name).collect();
    if named.is_empty() {
        return Err(bad(
            "err.study.layer",
            format!("the sheet has no line with layer {name}"),
        ));
    }
    let mut r = Reading {
        table: Table {
            layer: name.to_string(),
            sha256: mzlab_core::budget::sha256_hex(bytes),
            ..Table::default()
        },
        seen: Default::default(),
    };
    let long = (find(&head, "sample"), find(&head, "value"));
    if let (Some(sample), Some(value)) = long {
        read_long(&mut r, &head, &body, &named, sample, value);
    } else {
        read_wide(&mut r, &head, &body, &named)?;
    }
    let t = r.table;
    if t.columns.is_empty() {
        return Err(bad(
            "err.study.layer",
            format!("no column of {name} is in the sheet"),
        ));
    }
    Ok(t)
}

fn read_wide(r: &mut Reading, head: &[String], body: &[Vec<String>], named: &[&Row]) -> Result<()> {
    let mut used = Vec::new();
    for row in named {
        let hits: Vec<usize> = (0..head.len()).filter(|&i| head[i] == row.column).collect();
        match hits[..] {
            [i] => {
                used.push(i);
                r.table.columns.push(row.column.clone());
            }
            [] => r.table.absent.push(row.column.clone()),
            _ => {
                return Err(bad(
                    "err.study.layer",
                    format!("{} has two columns {}", r.table.layer, row.column),
                ))
            }
        }
    }
    let id = IDS
        .iter()
        .find_map(|n| find(head, n))
        .filter(|i| !used.contains(i))
        .unwrap_or(0);
    let label = find(head, "name").filter(|&i| i != id);
    let unit = find(head, "unit");
    let known = |i: usize| {
        i == id
            || Some(i) == label
            || Some(i) == unit
            || CONFIDENCE.iter().any(|n| head[i].eq_ignore_ascii_case(n))
    };
    r.table.not_used = (0..head.len())
        .filter(|&i| !used.contains(&i) && !known(i))
        .map(|i| head[i].clone())
        .collect();
    for row in body {
        let own = at(row, Some(id));
        if own.is_empty() {
            continue;
        }
        let values = used
            .iter()
            .map(|&i| r.value(row.get(i).map_or("", String::as_str)))
            .collect();
        let feature = Feature {
            id: r.unique(own),
            name: at(row, label),
            unit: at(row, unit),
            confidence: confidence(head, row),
            values,
        };
        r.table.features.push(feature);
    }
    Ok(())
}

fn read_long(
    r: &mut Reading,
    head: &[String],
    body: &[Vec<String>],
    named: &[&Row],
    sample: usize,
    value: usize,
) {
    r.table.long = true;
    let present: std::collections::BTreeSet<String> =
        body.iter().map(|row| at(row, Some(sample))).collect();
    for row in named {
        if present.contains(&row.column) {
            r.table.columns.push(row.column.clone());
        } else {
            r.table.absent.push(row.column.clone());
        }
    }
    r.table.not_used = present
        .iter()
        .filter(|s| !r.table.columns.contains(s))
        .cloned()
        .collect();
    let id = IDS
        .iter()
        .find_map(|n| find(head, n))
        .filter(|&i| i != sample && i != value)
        .unwrap_or(0);
    let (class, unit) = (find(head, "class"), find(head, "unit"));
    let columns = r.table.columns.clone();
    let mut index = std::collections::HashMap::new();
    for row in body {
        let Some(c) = columns.iter().position(|c| *c == at(row, Some(sample))) else {
            continue;
        };
        let (own, class) = (at(row, Some(id)), at(row, class));
        if own.is_empty() {
            continue;
        }
        let key = if class.is_empty() {
            own
        } else {
            format!("{class}: {own}")
        };
        let v = r.value(row.get(value).map_or("", String::as_str));
        // a second line of one feature in one sample is another feature, not an overwrite
        let mut k = 1;
        let i = loop {
            let slot: &mut (usize, Vec<bool>) =
                index.entry((key.clone(), k)).or_insert_with(|| {
                    let id = if k == 1 {
                        key.clone()
                    } else {
                        r.table.repeated += 1;
                        format!("{key} #{k}")
                    };
                    r.table.features.push(Feature {
                        id,
                        unit: at(row, unit),
                        confidence: confidence(head, row),
                        values: vec![None; columns.len()],
                        ..Feature::default()
                    });
                    (r.table.features.len() - 1, vec![false; columns.len()])
                });
            if !slot.1[c] {
                slot.1[c] = true;
                break slot.0;
            }
            k += 1;
        };
        let f = &mut r.table.features[i];
        f.values[c] = v;
        if f.unit != at(row, unit) {
            f.unit = "mixed".to_string();
        }
    }
}

/// The unit of a feature in a column: the sheet's, else the table's, else what the column name states.
pub(super) fn unit(row: &Row, f: &Feature) -> String {
    if !row.unit.is_empty() {
        row.unit.clone()
    } else if !f.unit.is_empty() {
        f.unit.clone()
    } else {
        unit_of(&row.column).to_string()
    }
}
