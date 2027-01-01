//! The attribution table (`attrib/1`) as CSV or TSV for other programs: the wide matrix of the areas and the long files, one line per cell, candidate or
//! decision. UTF-8, decimal point, the unit in the name of the column. An empty cell is a file with no peak, a zero is a measured zero. Every text passes
//! `csv_safe`, so a spreadsheet never runs a name as a formula.

use mzlab_core::csv_safe::text_cell;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

/// The files of `write`.
pub const KINDS: [&str; 5] = ["areas", "cells", "candidates", "decisions", "fbmn"];

struct Lines {
    out: String,
    sep: char,
    first: bool,
    transitions: bool,
}

impl Lines {
    fn raw(&mut self, s: &str) -> &mut Self {
        if !self.first {
            self.out.push(self.sep);
        }
        self.first = false;
        if s.contains([self.sep, '"', '\r', '\n']) {
            self.out.push('"');
            self.out.push_str(&s.replace('"', "\"\""));
            self.out.push('"');
        } else {
            self.out.push_str(s);
        }
        self
    }
    fn text(&mut self, s: &str) -> &mut Self {
        self.raw(&text_cell(s))
    }
    /// A number as the document has it; empty for a missing one.
    fn num(&mut self, v: Option<&Value>) -> &mut Self {
        match v.and_then(Value::f64) {
            Some(x) => self.raw(&format!("{x}")),
            None => self.raw(""),
        }
    }
    fn end(&mut self) {
        self.out.push('\n');
        self.first = true;
    }
    fn heading(&mut self, name: &str) {
        self.raw(name);
        if self.transitions && name == "q3" {
            self.raw("polarity");
        }
    }
    fn head(&mut self, names: &[&str]) {
        for n in names {
            self.heading(n);
        }
        self.end();
    }
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::str).unwrap_or("")
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).map_or(&[][..], Value::arr)
}

/// The name of each file; two files with one name are told apart by their key.
fn columns(files: &[Value]) -> Vec<String> {
    files
        .iter()
        .map(|f| {
            let name = s(f, "file");
            if files.iter().filter(|x| s(x, "file") == name).count() == 1 {
                name.to_string()
            } else {
                format!("{name} [{}]", s(f, "file_uid"))
            }
        })
        .collect()
}

/// A row beside its cells, which the document lists in the same order.
fn with_cells(doc: &Value) -> Result<Vec<(&Value, &[Value])>> {
    let (rows, cells, n) = (
        list(doc, "rows"),
        list(doc, "measures"),
        list(doc, "files").len(),
    );
    let same = rows.len() == cells.len()
        && rows.iter().zip(cells).all(|(r, c)| {
            r.get("id").and_then(Value::f64) == c.get("id").and_then(Value::f64)
                && list(c, "cells").len() == n
        });
    if !same {
        return Err(Error::new("err.pack.flowMember")
            .with("path", "attrib")
            .with("format", "attrib/1"));
    }
    Ok(rows
        .iter()
        .zip(cells)
        .map(|(r, c)| (r, list(c, "cells")))
        .collect())
}

/// The cells that open a line: the row (id, key), its m/z, the Q3 of a transition and its RT.
fn row_head(l: &mut Lines, r: &Value) {
    l.num(r.get("id"))
        .raw(s(r, "row_uid"))
        .num(r.get("mz"))
        .num(r.get("q3"));
    if l.transitions {
        l.text(s(r, "polarity"));
    }
    l.num(r.get("rt"));
}

fn areas(l: &mut Lines, doc: &Value) -> Result<()> {
    for n in ["row_id", "row_uid", "mz", "q3", "rt_min", "level", "name"] {
        l.heading(n);
    }
    for c in columns(list(doc, "files")) {
        l.text(&format!("{c} area_counts_s"));
    }
    l.end();
    for (r, cells) in with_cells(doc)? {
        row_head(l, r);
        l.text(s(r, "level")).text(s(r, "name"));
        for c in cells {
            l.num(c.get("area"));
        }
        l.end();
    }
    Ok(())
}

fn cells(l: &mut Lines, doc: &Value) -> Result<()> {
    l.head(&[
        "row_id",
        "row_uid",
        "mz",
        "q3",
        "rt_min",
        "file",
        "file_uid",
        "state",
        "area_counts_s",
        "height_counts",
        "apex_min",
        "width_min",
        "snr",
    ]);
    for (r, cells) in with_cells(doc)? {
        for (f, c) in list(doc, "files").iter().zip(cells) {
            row_head(l, r);
            l.text(s(f, "file"))
                .raw(s(f, "file_uid"))
                .raw(s(c, "state"));
            for k in ["area", "height", "apex", "width", "snr"] {
                l.num(c.get(k));
            }
            l.end();
        }
    }
    Ok(())
}

/// Rank 1 is the name the table shows, then its alternatives; a row nobody named has no line.
fn candidates(l: &mut Lines, doc: &Value) {
    l.head(&[
        "row_id", "row_uid", "mz", "q3", "rt_min", "rank", "level", "adduct", "name",
    ]);
    for r in list(doc, "rows") {
        // `Unknown` is the word of the table for a row without a level and without alternatives, not a candidate
        let named = s(r, "name") != "Unknown" || !s(r, "level").is_empty();
        let shown = named.then(|| s(r, "name"));
        let others = list(r, "alternatives").iter().filter_map(Value::str);
        for (k, name) in shown.into_iter().chain(others).enumerate() {
            row_head(l, r);
            l.raw(&(k + 1).to_string())
                .text(if k == 0 { s(r, "level") } else { "" })
                .text(s(r, "adduct"))
                .text(name)
                .end();
        }
    }
}

fn decisions(l: &mut Lines, doc: &Value) {
    l.head(&[
        "row_id", "row_uid", "proposed", "before", "decided", "reason", "date", "actor", "evidence",
    ]);
    let held = doc
        .get("decisions")
        .map_or(&[][..], |d| list(d, "decisions"));
    for d in held {
        let row = list(doc, "rows")
            .iter()
            .find(|r| s(r, "row_uid") == s(d, "row_uid"));
        l.num(row.and_then(|r| r.get("id"))).raw(s(d, "row_uid"));
        for k in [
            "proposed", "before", "level", "reason", "date", "actor", "evidence",
        ] {
            l.text(s(d, k));
        }
        l.end();
    }
}

/// The FBMN bundle writes the row id as `row ID`, `FEATURE_ID` and `SCANS`: this joins that one number to the key of the row.
fn fbmn(l: &mut Lines, doc: &Value) {
    l.head(&["row ID", "FEATURE_ID", "SCANS", "row_uid"]);
    for r in list(doc, "rows") {
        for _ in 0..3 {
            l.num(r.get("id"));
        }
        l.raw(s(r, "row_uid")).end();
    }
}

/// One file of `KINDS` from the text of an `attrib/1`; `tab` for TSV. Rows keep the order of the document.
pub fn write(attrib: &[u8], kind: &str, tab: bool) -> Result<String> {
    let doc = parse(attrib)
        .ok()
        .filter(|d| s(d, "schema") == "attrib/1")
        .ok_or_else(|| {
            Error::new("err.pack.flowMember")
                .with("path", "attrib")
                .with("format", "attrib/1")
        })?;
    let mut l = Lines {
        out: String::new(),
        sep: if tab { '\t' } else { ',' },
        first: true,
        transitions: list(&doc, "rows")
            .iter()
            .any(|r| r.get("q3").and_then(Value::f64).is_some() && !s(r, "polarity").is_empty()),
    };
    match kind {
        "areas" => areas(&mut l, &doc)?,
        "cells" => cells(&mut l, &doc)?,
        "candidates" => candidates(&mut l, &doc),
        "decisions" => decisions(&mut l, &doc),
        "fbmn" => fbmn(&mut l, &doc),
        _ => {
            return Err(Error::new("err.pack.flowKind")
                .with("kind", kind)
                .with("kinds", KINDS.join(", ")))
        }
    }
    Ok(l.out)
}
