//! A metadata table of the archive (Parquet) held in memory, column by column, with typed access to its scalar columns, its lists and its `parameters`.
use std::collections::HashMap;
use std::ops::Range;

use mzlab_parquet::{Column, ParquetFile, Values};

use super::container::Part;
use mzlab_core::error::Result;

pub struct Table {
    cols: HashMap<String, Column>,
    pub rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PVal {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
}

/// One entry of a `parameters` list (a cvParam, or a userParam when it has no accession).
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub accession: Option<String>,
    pub name: String,
    pub value: Option<PVal>,
    pub unit: Option<String>,
}

/// The entries of one column as options, whatever its length (a leaf that is not in the file: all `None`).
struct Entries<'a> {
    c: Option<&'a Column>,
    n: usize,
}

impl Entries<'_> {
    fn texts(&self) -> Vec<Option<String>> {
        match self.c.map(|c| (c, &c.values)) {
            Some((c, Values::Bytes(b))) => {
                let v: Vec<String> = (0..b.len())
                    .map(|i| String::from_utf8_lossy(b.get(i)).into_owned())
                    .collect();
                c.spread(&v)
            }
            _ => vec![None; self.n],
        }
    }
    fn ints(&self) -> Vec<Option<i64>> {
        self.c
            .and_then(|c| c.ints().ok())
            .unwrap_or_else(|| vec![None; self.n])
    }
    fn floats(&self) -> Vec<Option<f64>> {
        self.c.and_then(|c| c.dense_f64().ok()).map_or_else(
            || vec![None; self.n],
            |v| v.into_iter().map(|x| (!x.is_nan()).then_some(x)).collect(),
        )
    }
    fn bools(&self) -> Vec<Option<bool>> {
        match self.c.map(|c| (c, &c.values)) {
            Some((c, Values::Bool(v))) => c.spread(v),
            _ => vec![None; self.n],
        }
    }
}

/// One entry per row whatever the column holds (a damaged file may give fewer or more): the missing ones are `None`.
fn fit<T>(mut v: Vec<Option<T>>, rows: usize) -> Vec<Option<T>> {
    v.truncate(rows);
    v.resize_with(rows, || None);
    v
}

impl Table {
    pub fn load(f: &mut ParquetFile<Part>, max_rows: u64) -> Result<Table> {
        if f.meta.num_rows > max_rows {
            return Err(mzlab_core::error::Error::memory_budget());
        }
        let mut cols = HashMap::new();
        for l in 0..f.meta.leaves.len() {
            let name = f.meta.leaves[l].path.join(".");
            cols.insert(
                name,
                f.read_all(l)
                    .map_err(|e| super::pq_with(e, "a table of the archive"))?,
            );
        }
        Ok(Table {
            cols,
            rows: f.meta.num_rows as usize,
        })
    }

    /// What a column holds: `t` text, `i` integer, `f` float, `b` boolean, `-` not in the table.
    pub fn kind(&self, path: &str) -> char {
        match self.cols.get(path).map(|c| &c.values) {
            Some(Values::Bytes(_)) => 't',
            Some(Values::I32(_) | Values::I64(_)) => 'i',
            Some(Values::F32(_) | Values::F64(_)) => 'f',
            Some(Values::Bool(_)) => 'b',
            None => '-',
        }
    }

    pub fn bools(&self, path: &str) -> Vec<Option<bool>> {
        fit(self.entries(path).bools(), self.rows)
    }

    pub fn has(&self, path: &str) -> bool {
        self.cols.contains_key(path)
    }

    fn entries(&self, path: &str) -> Entries<'_> {
        Entries {
            c: self.cols.get(path),
            n: self.rows,
        }
    }

    pub fn f64s(&self, path: &str) -> Vec<Option<f64>> {
        fit(self.entries(path).floats(), self.rows)
    }

    pub fn ints(&self, path: &str) -> Vec<Option<i64>> {
        fit(self.entries(path).ints(), self.rows)
    }

    pub fn texts(&self, path: &str) -> Vec<Option<String>> {
        fit(self.entries(path).texts(), self.rows)
    }

    /// The entries of each row of the list column `path` (one range per row; a null or empty list is an empty range).
    pub fn spans(&self, path: &str) -> Vec<Range<usize>> {
        let Some(c) = self.cols.get(path) else {
            return vec![0..0; self.rows];
        };
        c.row_spans()
    }

    /// The `parameters` of every row under `prefix` (`parameters`, `isolation_window.parameters`, ...).
    pub fn params(&self, prefix: &str) -> Vec<Vec<Param>> {
        let key = |s: &str| format!("{prefix}.list.item.{s}");
        if !self.has(&key("name")) {
            return vec![Vec::new(); self.rows];
        }
        let spans = self.spans(&key("name"));
        let (acc, unit, name) = (
            self.entries(&key("accession")).texts(),
            self.entries(&key("unit")).texts(),
            self.entries(&key("name")).texts(),
        );
        let (vi, vf) = (
            self.entries(&key("value.integer")).ints(),
            self.entries(&key("value.float")).floats(),
        );
        let (vs, vb) = (
            self.entries(&key("value.string")).texts(),
            self.entries(&key("value.boolean")).bools(),
        );
        let at = |i: usize| -> Option<Param> {
            let value = vi
                .get(i)
                .copied()
                .flatten()
                .map(PVal::Int)
                .or_else(|| vf.get(i).copied().flatten().map(PVal::Float))
                .or_else(|| vs.get(i).cloned().flatten().map(PVal::Text))
                .or_else(|| vb.get(i).copied().flatten().map(PVal::Bool));
            Some(Param {
                accession: acc.get(i).cloned().flatten(),
                name: name.get(i)?.clone()?,
                value,
                unit: unit.get(i).cloned().flatten(),
            })
        };
        let mut rows: Vec<Vec<Param>> = spans
            .into_iter()
            .map(|r| r.filter_map(&at).collect())
            .collect();
        rows.resize(self.rows, Vec::new());
        rows
    }

    /// A column inside a list (`scan_windows.list.item.scan_window_lower_limit`, a list of doubles): its numbers per row.
    pub fn list_f64(&self, path: &str) -> Vec<Vec<f64>> {
        let spans = self.spans(path);
        let v = self.entries(path).floats();
        spans
            .into_iter()
            .map(|r| r.filter_map(|i| v.get(i).copied().flatten()).collect())
            .collect()
    }
}
