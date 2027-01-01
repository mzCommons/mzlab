//! The sheet of features: the rows the page zips into an xlsx and the same sheet as CSV with `;`.

use super::*;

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
    c.transition_head(&mut head);
    for f in columns(c.samples) {
        head.push(format!("{f} area"));
        head.push(format!("{f} state"));
    }
    if qc_rsd {
        // the view of the page («per family» tables): the ions of the row, so that no export reads the rows one by one
        if !c.table.member_start.is_empty() {
            head.push("family_size".into());
        }
        head.extend(crate::qc_rsd::head(c));
    }
    if let Some(m) = mobility(c) {
        head.extend(m.head());
    }
    if tagged(c) {
        head.push("tags".into());
    }
    if c.table.tp.has_review() {
        head.extend(REVIEW_HEAD.map(String::from));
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
    ]);
    if let Some(&q3) = t.q3.get(r) {
        row.push(Some(Cell::Num(q3)));
        row.push(c.transition_polarity(r).map(Cell::Text));
    }
    row.push(Some(Cell::Num(t.rt[r])));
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
        if !t.member_start.is_empty() {
            row.push(Some(Cell::Num(t.family_size(r) as f64)));
        }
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

/// The cells of the `REVIEW_HEAD` columns.
fn review_cells(c: &Ctx, r: usize, row: &mut Vec<Option<Cell>>) {
    row.push(Some(Cell::Text(c.table.tp.review_reason(r))));
    row.extend(c.table.tp.review_measures(r).map(|v| v.map(Cell::Num)));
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
    let review = c.table.tp.has_review();
    for (i, h) in sheet_head(c, qc_rsd).iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(h);
    }
    o.raw("]");
    let mut row = Vec::new();
    for r in c.row_iter() {
        sheet_row(c, r, &mut row, qc_rsd.then_some(&qc[..]));
        o.0.push_str(",[");
        if review {
            review_cells(c, r, &mut row);
        }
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
    let review = c.table.tp.has_review();
    let head: Vec<String> = sheet_head(c, false)
        .iter()
        .map(|h| text_cell(h).into_owned())
        .collect();
    head_line(&mut out, &head, ';');
    let mut row = Vec::new();
    for r in c.row_iter() {
        sheet_row(c, r, &mut row, None);
        if review {
            review_cells(c, r, &mut row);
        }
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
