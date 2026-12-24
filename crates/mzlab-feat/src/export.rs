//! The files that leave the table, written here so the site and the desktop give the same bytes: the CSV "full" for mzmine (and for readers that follow
//! its columns), the FBMN quantification table and, in `export_ms`, the MGF and the SIRIUS `.ms`. Numbers only: no name, no identification.
//!
//! The rows are those of the view (every row without one) and the areas are the normalised ones when there is a view. A cell with no peak has no area
//! and no height; the state of every cell is written with its exact word, so a reader that counts only `DETECTED` (as Attributio does) never counts a
//! filled or targeted cell.

use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA, CELL_TARGETED};
use crate::export_write::{collect, flush, write_fix, write_quoted, write_sig8};
use crate::norm::measured;
use crate::samples::Sample;
use crate::view::View;
use mzlab_core::csv_safe::text_cell;
use std::fmt::Write;

/// What every writer reads.
pub struct Ctx<'a> {
    pub table: &'a Aligned,
    pub samples: &'a [Sample],
    pub view: Option<&'a View>,
    pub table_sha256: &'a str,
    /// Polarity of the table: 1 or -1.
    pub polarity: i8,
}

impl Ctx<'_> {
    /// Rows to write, ascending.
    pub fn rows(&self) -> Vec<usize> {
        self.view.map_or_else(
            || (0..self.table.len()).collect(),
            |v| v.rows.iter().map(|&r| r as usize).collect(),
        )
    }

    /// Area of a cell: normalised when there is a view, else as measured; None where the file has no peak.
    pub fn area(&self, row: usize, file: usize) -> Option<f64> {
        match self.view {
            Some(v) => v.area_at(self.table, row, file),
            None => measured(self.table, row, file),
        }
    }

    /// Height of a cell: as measured, or minus the blank with the height subtraction of the view; None where the file has no peak.
    pub fn height(&self, row: usize, file: usize) -> Option<f64> {
        match self.view {
            Some(v) => v.height_at(self.table, row, file),
            None => measured(self.table, row, file)
                .map(|_| f64::from(self.table.height[row * self.table.n_files + file])),
        }
    }

    /// Lines `# ...` that open the formats that allow comments.
    pub fn header(&self) -> Vec<String> {
        crate::report::header_lines(self.table, self.samples, self.view, self.table_sha256)
    }
}

/// `v` rounded to `d` decimals, written without trailing zeros (the way the page writes `+x.toFixed(d)`).
pub(crate) fn fix(v: f64, d: usize) -> String {
    let mut s = String::new();
    write_fix(&mut s, v, d);
    s
}

/// `v` with 8 significant digits (the way the page writes `toPrecision(8)`).
pub(crate) fn sig8(v: f64) -> String {
    let mut s = String::new();
    write_sig8(&mut s, v);
    s
}

/// An area cell: empty where the file has no peak or no normalisation factor (NaN), never 0 (a zero would read as a measured clean cell).
pub(crate) fn area_text(a: Option<f64>) -> String {
    a.filter(|v| v.is_finite()).map_or(String::new(), sig8)
}

/// File name without its extension, the name of the sample in the columns.
pub(crate) fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(a, _)| a)
}

fn state_word(state: u8, mzmine: bool) -> &'static str {
    match state {
        CELL_DETECTED => "DETECTED",
        CELL_TARGETED if mzmine => "ESTIMATED",
        CELL_TARGETED => "TARGETED",
        CELL_FILLED if mzmine => "ESTIMATED",
        CELL_FILLED => "FILLED",
        _ => "UNKNOWN",
    }
}

/// One header line: every cell between quotes when it needs them, then a line break.
fn head_line(out: &mut String, cells: &[String], sep: char) {
    for (i, h) in cells.iter().enumerate() {
        if i > 0 {
            out.push(sep);
        }
        write_quoted(out, h, sep);
    }
    out.push('\n');
}

/// The meta of a row of the table: its `rt_range` edges (finite only) and charge.
fn edges(c: &Ctx, r: usize) -> (Option<f32>, Option<f32>, Option<i8>) {
    let t = c.table;
    if t.meta.is_empty() {
        return (None, None, None);
    }
    let q = t.meta.get(r);
    (
        Some(q.rt_lo).filter(|x| x.is_finite()),
        Some(q.rt_hi).filter(|x| x.is_finite()),
        Some(q.charge),
    )
}

/// The CSV "full" of mzmine: `id, mz, rt, rt_range:min, rt_range:max, charge` and, for every file, `datafile:<F>:area|height|feature_state`.
/// `mzmine_states` writes `ESTIMATED` for the filled and targeted cells, for readers that know only mzmine's words; without it they keep their own.
/// Rows go straight into the output (no cell is a `String`); it goes out in pieces of `CHUNK` bytes.
pub fn csv_full(c: &Ctx, mzmine_states: bool) -> String {
    collect(|e| csv_full_to(c, mzmine_states, e))
}

/// `csv_full` with `na_state`: a cell the file did not measure (`CELL_NA`) is written `NA` instead of `UNKNOWN`.
pub fn csv_full_na(c: &Ctx, mzmine_states: bool) -> String {
    collect(|e| csv_full_na_to(c, mzmine_states, e))
}

/// `csv_full` in pieces through `emit`.
pub fn csv_full_to(c: &Ctx, mzmine_states: bool, emit: &mut dyn FnMut(&str)) {
    csv_rows(c, mzmine_states, false, false, false, emit);
}

/// `csv_full_na` in pieces through `emit`.
pub fn csv_full_na_to(c: &Ctx, mzmine_states: bool, emit: &mut dyn FnMut(&str)) {
    csv_rows(c, mzmine_states, true, false, false, emit);
}

/// `csv_full_to` / `csv_full_na_to` with the opt-in `blank_fold` column at the end of every row.
pub fn csv_full_fold_to(c: &Ctx, mzmine_states: bool, na_state: bool, emit: &mut dyn FnMut(&str)) {
    csv_rows(c, mzmine_states, na_state, true, false, emit);
}

/// `csv_full_fold_to` with the opt-in QC columns too: `qc_rsd_area`, `qc_rsd_height`, `qc_rsd_norm` (only with a normalisation) and `qc_n`, after `blank_fold`.
pub fn csv_full_cols_to(
    c: &Ctx,
    mzmine_states: bool,
    na_state: bool,
    (blank_fold, qc_rsd): (bool, bool),
    emit: &mut dyn FnMut(&str),
) {
    csv_rows(c, mzmine_states, na_state, blank_fold, qc_rsd, emit);
}

/// The name of each file in the header of a table: without its extension, or with it where another file has the same stem (`S1.raw` beside `S1.mzML`).
fn columns(samples: &[Sample]) -> Vec<&str> {
    let mut seen = std::collections::HashMap::new();
    for s in samples {
        *seen.entry(stem(&s.file)).or_insert(0) += 1;
    }
    let name = |s| if seen[stem(s)] > 1 { s } else { stem(s) };
    samples.iter().map(|s| name(s.file.as_str())).collect()
}

/// The header of the CSV full: the fixed columns, three per file, then the opt-in `blank_fold` and QC RSD columns.
fn csv_head(c: &Ctx, blank_fold: bool, qc_rsd: bool) -> Vec<String> {
    let mut head: Vec<String> = ["id", "mz", "rt", "rt_range:min", "rt_range:max", "charge"]
        .map(String::from)
        .to_vec();
    let files = columns(c.samples);
    for f in &files {
        for col in ["area", "height", "feature_state"] {
            head.push(format!("datafile:{f}:{col}"));
        }
    }
    // the table kept the S/N of its cells (`cell_snr` of `features.align`): one more column per file, after the others; empty cells: no detected peak
    if !c.table.snr.is_empty() {
        for f in &files {
            head.push(format!("datafile:{f}:snr"));
        }
    }
    if blank_fold {
        head.push("blank_fold".into());
    }
    if qc_rsd {
        head.extend(crate::qc_rsd::head(c));
    }
    head.extend((!c.table.tp.is_empty()).then(|| "tp_status".to_string()));
    if let Some(m) = mobility(c) {
        head.extend(m.head());
    }
    if tagged(c) {
        head.push("tags".into());
    }
    head
}

/// The S/N cells of row `r` (one per file) when the table kept them; nothing otherwise.
fn write_snr(out: &mut String, t: &crate::table::Aligned, r: usize) {
    if t.snr.is_empty() {
        return;
    }
    for &v in &t.snr[r * t.n_files..(r + 1) * t.n_files] {
        out.push(',');
        if v.is_finite() {
            write_sig8(out, f64::from(v));
        }
    }
}

/// The view carries user tags: the export gets a last `tags` column (words joined by `;`); a table without tags keeps its old bytes.
fn tagged(c: &Ctx) -> bool {
    c.view.is_some_and(|v| !v.tags.is_empty())
}

/// The mobility of the rows when the view carries it: three columns before the tags; a table without it keeps its old bytes.
fn mobility<'a>(c: &Ctx<'a>) -> Option<&'a crate::row_mobility::Mobility> {
    c.view.map(|v| &v.mobility).filter(|m| !m.is_empty())
}

/// The last columns of a row: the mobility and the CCS, then the tags.
fn write_last(out: &mut String, c: &Ctx, id: u32) {
    for v in mobility(c).into_iter().flat_map(|m| m.cells(id)) {
        out.push(',');
        if let Some(v) = v {
            write_sig8(out, v);
        }
    }
    if let Some(v) = c.view.filter(|v| !v.tags.is_empty()) {
        out.push(',');
        write_quoted(out, &text_cell(&v.tags.of(id).join(";")), ',');
    }
}

/// `na_state` is the opt-in of the step: off, every cell without a peak is `UNKNOWN` (the bytes before the parameter). `blank_fold` is the opt-in of the
/// last column: the fold of the first blank rule of the view (sample level over blank level, `Rule::BlankWith`); empty with no blank rule or no blank level.
fn csv_rows(
    c: &Ctx,
    mzmine_states: bool,
    na_state: bool,
    blank_fold: bool,
    qc_rsd: bool,
    emit: &mut dyn FnMut(&str),
) {
    let t = c.table;
    let head = csv_head(c, blank_fold, qc_rsd);
    let qc = crate::qc_rsd::qc_files(c.samples);
    let folds = if blank_fold {
        c.view
            .and_then(|v| v.blank_folds(t, c.samples).ok().flatten())
    } else {
        None
    };
    let mut out = String::new();
    head_line(&mut out, &head, ',');
    for &r in &c.rows() {
        let (lo, hi, charge) = edges(c, r);
        let _ = write!(out, "{},", t.id(r));
        write_fix(&mut out, t.mz[r], 5);
        out.push(',');
        write_fix(&mut out, t.rt[r], 4);
        for e in [lo, hi] {
            out.push(',');
            if let Some(x) = e {
                write_fix(&mut out, f64::from(x), 4);
            }
        }
        out.push(',');
        if let Some(z) = charge {
            let _ = write!(out, "{z}");
        }
        for k in 0..t.n_files {
            let a = c.area(r, k);
            out.push(',');
            if let Some(v) = a.filter(|v| v.is_finite()) {
                write_sig8(&mut out, v);
            }
            out.push(',');
            if let Some(h) = a.and_then(|_| c.height(r, k)) {
                write_sig8(&mut out, h);
            }
            out.push(',');
            let st = t.state[r * t.n_files + k];
            out.push_str(if na_state && st == CELL_NA {
                "NA"
            } else {
                state_word(if a.is_some() { st } else { CELL_ABSENT }, mzmine_states)
            });
        }
        write_snr(&mut out, t, r);
        if blank_fold {
            out.push(',');
            if let Some(f) = folds.as_ref().and_then(|f| f[r]).filter(|f| f.is_finite()) {
                write_sig8(&mut out, f);
            }
        }
        if qc_rsd {
            for v in crate::qc_rsd::cells(c, &qc, r) {
                out.push(',');
                if let Some(v) = v {
                    // `qc_n` is a whole number: sig8 writes it without a fraction
                    write_sig8(&mut out, v);
                }
            }
        }
        // the table of `tp.link`: what the row is; a table without products keeps its old bytes
        if let Some(&s) = t.tp.status.get(r) {
            out.push(',');
            out.push_str(crate::tp_block::status_word(s));
        }
        write_last(&mut out, c, t.id(r));
        out.push('\n');
        flush(&mut out, emit);
    }
    emit(&out);
}

/// The quantification table that FBMN reads: `row ID, row m/z, row retention time`, the ion-identity columns (-1 = none; `best ion` and
/// `neutral M mass` come from the identity of the row when it has a hypothesis) and `<sample>.mzML Peak area`.
pub fn quant(c: &Ctx) -> String {
    collect(|e| quant_to(c, e))
}

/// `quant` in pieces through `emit`.
pub fn quant_to(c: &Ctx, emit: &mut dyn FnMut(&str)) {
    let t = c.table;
    let names = crate::rowident::adduct_names();
    let mut head: Vec<String> = [
        "row ID",
        "row m/z",
        "row retention time",
        "correlation group ID",
        "annotation network number",
        "best ion",
        "neutral M mass",
    ]
    .map(String::from)
    .to_vec();
    head.extend(
        c.samples
            .iter()
            .map(|s| format!("{}.mzML Peak area", stem(&s.file))),
    );
    let mut out = String::new();
    head_line(&mut out, &head, ',');
    for &r in &c.rows() {
        let named = !t.ident.is_empty() && t.ident.src[r] >> 1 != 0;
        let ion = if named {
            names
                .get(usize::from(t.ident.ion[r]).wrapping_sub(1))
                .copied()
                .unwrap_or("")
        } else {
            ""
        };
        let _ = write!(out, "{},", t.id(r));
        write_fix(&mut out, t.mz[r], 5);
        out.push(',');
        write_fix(&mut out, t.rt[r], 4);
        out.push_str(",-1,-1,");
        write_quoted(&mut out, ion, ',');
        out.push(',');
        if named {
            write_fix(&mut out, t.ident.neutral[r], 5);
        }
        for k in 0..t.n_files {
            out.push(',');
            match c.area(r, k) {
                None => out.push('0'),
                Some(v) if v.is_finite() => write_sig8(&mut out, v),
                Some(_) => {}
            }
        }
        out.push('\n');
        flush(&mut out, emit);
    }
    emit(&out);
}

/// One cell of a row of the sheet; text is a state word, or (`Owned`) the tags of the row.
#[derive(Clone)]
enum Cell {
    Num(f64),
    Text(&'static str),
    Owned(String),
}

/// Header of the sheet that the page writes as xlsx and as CSV with `;`: `id, mz, rt, rt_range:min, rt_range:max, charge` and, for every file,
/// `<F> area` and `<F> state`.
fn sheet_head(c: &Ctx, qc_rsd: bool) -> Vec<String> {
    let mut head: Vec<String> = ["id", "mz", "rt", "rt_range:min", "rt_range:max", "charge"]
        .map(String::from)
        .to_vec();
    for f in columns(c.samples) {
        head.push(format!("{f} area"));
        head.push(format!("{f} state"));
    }
    if qc_rsd {
        head.extend(crate::qc_rsd::head(c));
    }
    if let Some(m) = mobility(c) {
        head.extend(m.head());
    }
    if tagged(c) {
        head.push("tags".into());
    }
    head
}

/// Fills `row` (cleared first, so one buffer serves every row) with the cells of the row `r` of the view; None where there is nothing to write.
/// The areas are the ones of `Ctx::area`.
fn sheet_row(c: &Ctx, r: usize, row: &mut Vec<Option<Cell>>, qc: Option<&[usize]>) {
    let t = c.table;
    let (lo, hi, charge) = edges(c, r);
    row.clear();
    row.extend([
        Some(Cell::Num(f64::from(t.id(r)))),
        Some(Cell::Num(t.mz[r])),
        Some(Cell::Num(t.rt[r])),
    ]);
    row.extend([lo, hi].map(|e| e.map(|x| Cell::Num(f64::from(x)))));
    row.push(charge.map(|z| Cell::Num(f64::from(z))));
    for k in 0..t.n_files {
        let a = c.area(r, k);
        row.push(a.map(Cell::Num));
        row.push(Some(Cell::Text(state_word(
            if a.is_some() {
                t.state[r * t.n_files + k]
            } else {
                CELL_ABSENT
            },
            false,
        ))));
    }
    if let Some(qc) = qc {
        row.extend(
            crate::qc_rsd::cells(c, qc, r)
                .into_iter()
                .map(|v| v.map(Cell::Num)),
        );
    }
    if let Some(m) = mobility(c) {
        row.extend(m.cells(t.id(r)).map(|v| v.map(Cell::Num)));
    }
    if let Some(v) = c.view.filter(|v| !v.tags.is_empty()) {
        row.push(Some(Cell::Owned(v.tags.of(t.id(r)).join(";"))));
    }
}

/// The rows of the sheet of features for the xlsx that the page zips: `{"hojas":[{"nombre":"Features","filas":[[header],[row]...]}]}`, a cell with nothing is `null`.
pub fn xlsx_rows(c: &Ctx) -> String {
    collect(|e| xlsx_rows_to(c, e))
}

/// `xlsx_rows` in pieces through `emit`.
pub fn xlsx_rows_to(c: &Ctx, emit: &mut dyn FnMut(&str)) {
    xlsx_rows_with(c, false, emit);
}

/// `xlsx_rows_to` with the QC RSD columns at the end of every row (the opt-in columns of the table view; the header names them).
pub fn xlsx_rows_qc_to(c: &Ctx, emit: &mut dyn FnMut(&str)) {
    xlsx_rows_with(c, true, emit);
}

fn xlsx_rows_with(c: &Ctx, qc_rsd: bool, emit: &mut dyn FnMut(&str)) {
    use mzlab_core::json::Out;
    let qc = crate::qc_rsd::qc_files(c.samples);
    let mut o = Out::default();
    o.raw("{\"hojas\":[{\"nombre\":\"Features\",\"filas\":[[");
    for (i, h) in sheet_head(c, qc_rsd).iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(h);
    }
    o.raw("]");
    let mut row = Vec::new();
    for &r in &c.rows() {
        sheet_row(c, r, &mut row, qc_rsd.then_some(&qc[..]));
        o.0.push_str(",[");
        for (j, cell) in row.iter().enumerate() {
            if j > 0 {
                o.0.push(',');
            }
            match cell {
                Some(Cell::Num(v)) if v.is_finite() => {
                    let _ = write!(o.0, "{v}");
                }
                Some(Cell::Num(_)) | None => o.0.push_str("null"),
                Some(Cell::Text(s)) => {
                    o.str(s);
                }
                Some(Cell::Owned(s)) => {
                    o.str(s);
                }
            }
        }
        o.0.push(']');
        flush(&mut o.0, emit);
    }
    o.raw("]}]}");
    emit(&o.0);
}

/// The same sheet as text for a spreadsheet: UTF-8, `;` between cells, a cell with `;`, quote or line break between quotes, numbers as `fix`/`sig8` would.
pub fn csv_semicolon(c: &Ctx) -> String {
    collect(|e| csv_semicolon_to(c, e))
}

/// `csv_semicolon` in pieces through `emit`.
pub fn csv_semicolon_to(c: &Ctx, emit: &mut dyn FnMut(&str)) {
    let mut out = String::new();
    // a column is named after its file, and a name can start with `=`
    let head: Vec<String> = sheet_head(c, false)
        .iter()
        .map(|h| text_cell(h).into_owned())
        .collect();
    head_line(&mut out, &head, ';');
    let mut row = Vec::new();
    for &r in &c.rows() {
        sheet_row(c, r, &mut row, None);
        for (j, cell) in row.iter().enumerate() {
            if j > 0 {
                out.push(';');
            }
            match cell {
                Some(Cell::Num(v)) if v.is_finite() => write_sig8(&mut out, *v),
                Some(Cell::Text(s)) => out.push_str(s),
                Some(Cell::Owned(s)) => write_quoted(&mut out, &text_cell(s), ';'),
                _ => {}
            }
        }
        out.push('\n');
        flush(&mut out, emit);
    }
    emit(&out);
}
