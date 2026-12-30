//! The result sheets of the workbook of a run (`report.methods_sheet@1`): the products of the transformation and their areas in time, read from
//! the `tptab/1` the run wrote. The owner asked for the whole study as tables and a workbook to download, not as prose (24 Dec 2026), so the
//! results come out of the same command as the methods and in the same file. Codes become words here; every number stays the number of the run.

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};
use mzlab_core::smallint::rounded_one;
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
    "largest area (treated files)",
    "largest height (treated files)",
    "time of the maximum (min)",
    "time of the maximum / parent half-life",
    "still rising at the last time",
    "in the t0",
    "in the blank or the dark control",
];

fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::f64)
}

/// An area or a height with the figures of the record: one decimal, more when it is small.
fn intensity(v: Option<f64>) -> Cell {
    num(v.map(rounded_one), usize::MAX)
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

/// A `yes`/`no` of a boolean of the record; `null` = no control file measured the row; empty when the record has none.
fn flag(v: &Value, key: &str) -> Cell {
    match v.get(key) {
        Some(Value::Bool(b)) => word(if *b { "yes" } else { "no" }),
        Some(Value::Null) => word("not measured"),
        _ => Cell::Empty,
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
        word(
            if whole(row, "via") & crate::tp_block::VIA_NO_PROMINENCE != 0 {
                "unexplained (no local prominence)"
            } else {
                status_of(whole(row, "status"))
            },
        ),
        word(kinship_of(whole(row, "kinship"))),
        word(&via_of(whole(row, "via"))),
        num(number(row, "n_det"), usize::MAX),
        intensity(number(row, "max_area")),
        intensity(number(row, "max_height")),
        num(number(row, "tmax"), 3),
        num(median, 3),
        rising,
        flag(row, "in_t0"),
        flag(row, "in_blank"),
    ]
}

/// The title of each file at time 0, then of each treated file: its time, its series when the run has two or more, and the number of the replicate
/// when that is not enough.
fn time_heads(doc: &Value, t0: usize) -> Vec<String> {
    let list = |key: &str| doc.get(key).map(|v| v.arr().to_vec()).unwrap_or_default();
    let mut series = list("t0_series");
    series.resize(t0, Value::Null);
    series.extend(list("time_series"));
    let mut heads: Vec<String> = Vec::new();
    let times = list("times");
    let times = std::iter::repeat_n(0.0, t0).chain(times.iter().filter_map(Value::f64));
    for (i, t) in times.enumerate() {
        let mut head = format!("t = {t} min");
        if let Some(s) = series.get(i).and_then(Value::str).filter(|s| !s.is_empty()) {
            head = format!("{head}, {s}");
        }
        heads.push(head);
    }
    let same = |i: usize, upto: usize| heads[..upto].iter().filter(|h| **h == heads[i]).count();
    (0..heads.len())
        .map(|i| match same(i, heads.len()) {
            1 => heads[i].clone(),
            _ => format!("{}, replicate {}", heads[i], same(i, i) + 1),
        })
        .collect()
}

/// The areas of every row in the files at time 0 and in every treated file of the run: one column per file, in the order of the record. A file that
/// did not measure the row leaves its cell empty: a chart of the sheet draws a gap there, where a word would count as 0.
fn kinetic_rows(doc: &Value, rows: &[Value]) -> Vec<Vec<Cell>> {
    let mut head = vec![word("feature"), word("change")];
    let areas = |row: &Value, key: &str| row.get(key).map(|v| v.arr().to_vec()).unwrap_or_default();
    let t0 = rows.first().map_or(0, |r| areas(r, "t0_areas").len());
    head.extend(time_heads(doc, t0).iter().map(|h| text(h)));
    let mut out = vec![head];
    for row in rows {
        let mut line = vec![num(number(row, "id"), usize::MAX), changed(row, "delta")];
        for key in ["t0_areas", "series"] {
            line.extend(areas(row, key).iter().map(|a| intensity(a.f64())));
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
