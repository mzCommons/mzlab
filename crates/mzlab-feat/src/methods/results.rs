//! The result sheets of the workbook of a run (`report.methods_sheet@1`): the products of the transformation and their areas in time, read from
//! the `tptab/1` the run wrote. The owner asked for the whole study as tables and a workbook to download, not as prose (24 Dec 2026), so the
//! results come out of the same command as the methods and in the same file. Codes become words here; every number stays the number of the run.

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};
use mzlab_core::xlsx::{num, text, word, Cell, Sheet};

use crate::tp_block::{
    KIN_CERTAIN, KIN_DOUBTFUL, KIN_POSSIBLE, KIN_PROBABLE, ST_CONTROL, ST_ISF, ST_PARENT, ST_TP,
    ST_UNEXPLAINED, VIA_CLEAVAGE, VIA_IMPORTED, VIA_MS2, VIA_NETWORK, VIA_RULE,
};

const PRODUCTS: &str = "Products";
const KINETICS: &str = "Kinetics (areas)";

/// The header of the products sheet.
const HEAD: [&str; 18] = [
    "feature",
    "m/z",
    "RT (min)",
    "change",
    "neutral formula",
    "ion formula",
    "mass error (ppm)",
    "status",
    "kinship with the parent",
    "explained by",
    "files with a peak",
    "largest area",
    "largest height",
    "time of the maximum (min)",
    "time of the maximum / parent half-life",
    "still rising at the last time",
    "in the t0",
    "in the blank",
];

fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::f64)
}

fn whole(v: &Value, key: &str) -> u8 {
    number(v, key).unwrap_or(0.0).clamp(0.0, 255.0) as u8
}

/// The status of a row as the word of `tp/2`.
fn status_of(code: u8) -> &'static str {
    match code {
        ST_TP => "product",
        ST_CONTROL => "control",
        ST_ISF => "fragment in the source",
        ST_UNEXPLAINED => "formed, not explained",
        ST_PARENT => "parent",
        _ => "",
    }
}

/// The kinship of a row with the parent, as a word.
fn kinship_of(code: u8) -> &'static str {
    match code {
        KIN_DOUBTFUL => "doubtful",
        KIN_POSSIBLE => "possible",
        KIN_PROBABLE => "probable",
        KIN_CERTAIN => "certain",
        _ => "none",
    }
}

/// What explains a row: the bits of `via` as words, in the order of the block.
fn via_of(bits: u8) -> String {
    let names = [
        (VIA_RULE, "rule"),
        (VIA_CLEAVAGE, "cleavage"),
        (VIA_IMPORTED, "imported"),
        (VIA_MS2, "MS2"),
        (VIA_NETWORK, "network"),
    ];
    let mut out = String::new();
    for (bit, name) in names {
        if bits & bit != 0 {
            if !out.is_empty() {
                out.push_str(", ");
            }
            out.push_str(name);
        }
    }
    out
}

/// A `yes`/`no` of a boolean of the record, empty when the record has none.
fn flag(v: &Value, key: &str) -> Cell {
    match v.get(key).and_then(Value::bool) {
        Some(b) => word(if b { "yes" } else { "no" }),
        None => Cell::Empty,
    }
}

/// The text of a key of the `change` object of a row.
fn changed(row: &Value, key: &str) -> Cell {
    match row.get("change").and_then(|c| c.get(key)) {
        Some(Value::Str(s)) => text(s),
        Some(Value::Num(x)) => Cell::Num(*x),
        _ => Cell::Empty,
    }
}

/// One row of the products sheet.
fn product_row(row: &Value) -> Vec<Cell> {
    let half = row.get("tmax_over_half_life");
    let median = half.and_then(|h| number(h, "median"));
    let rising = half
        .and_then(|h| number(h, "n_still_rising"))
        .map(|n| word(if n > 0.0 { "yes" } else { "no" }))
        .unwrap_or(Cell::Empty);
    vec![
        num(number(row, "id"), usize::MAX),
        num(number(row, "mz"), 6),
        num(number(row, "rt"), 3),
        changed(row, "delta"),
        changed(row, "neutral_formula"),
        changed(row, "ion_formula"),
        changed(row, "ppm"),
        word(status_of(whole(row, "status"))),
        word(kinship_of(whole(row, "kinship"))),
        word(&via_of(whole(row, "via"))),
        num(number(row, "n_det"), usize::MAX),
        num(number(row, "max_area"), 1),
        num(number(row, "max_height"), 1),
        num(number(row, "tmax"), 3),
        num(median, 3),
        rising,
        flag(row, "in_t0"),
        flag(row, "in_blank"),
    ]
}

/// The areas of every row at every time of the run: one column per time, in the order of the record.
fn kinetic_rows(doc: &Value, rows: &[Value]) -> Vec<Vec<Cell>> {
    let times: Vec<f64> = match doc.get("times") {
        Some(v) => v.arr().iter().filter_map(Value::f64).collect(),
        None => vec![],
    };
    let mut head = vec![word("feature"), word("change")];
    head.extend(times.iter().map(|t| text(&format!("t = {t} min"))));
    let mut out = vec![head];
    for row in rows {
        let mut line = vec![num(number(row, "id"), usize::MAX), changed(row, "delta")];
        if let Some(v) = row.get("series") {
            line.extend(v.arr().iter().map(|a| num(a.f64(), 1)));
        }
        out.push(line);
    }
    out
}

/// The sheets of the results of a run: the products of the transformation and their areas in time, from the `tptab/1` of the run. Without that
/// record (a run with no products, or a caller that has none) there is no sheet: the workbook is the methods alone.
pub fn result_sheets(products: Option<&[u8]>) -> Result<Vec<Sheet>> {
    let Some(bytes) = products else {
        return Ok(vec![]);
    };
    let doc = parse(bytes)?;
    let rows: Vec<Value> = doc
        .get("rows")
        .map(|v| v.arr().to_vec())
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let mut table = vec![HEAD.iter().map(|h| word(h)).collect::<Vec<Cell>>()];
    table.extend(rows.iter().map(product_row));
    Ok(vec![
        Sheet::new(PRODUCTS, table),
        Sheet::new(KINETICS, kinetic_rows(&doc, &rows)),
    ])
}

#[cfg(test)]
#[path = "results_tests.rs"]
mod tests;
