//! The `semi` slot of `feature-slots/1`: the semi-quantitative estimate of one row, read from the CSV of `quant.semi_estimate` given beside the table. The
//! estimate is copied as the step wrote it (`conc_estimate*`) and is always marked `calibrated: false`; nothing is recomputed here. A CSV of another table
//! (another row count, an id it lacks or repeats, another m/z, RT or area) is `err.semi.table`, never ignored.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;

use crate::aligned::Aligned;

/// The columns of the estimate, in the order of the step's CSV, after `id,mz,rt_min,area`.
const COLS: [&str; 7] = [
    "conc_estimate",
    "conc_estimate_low",
    "conc_estimate_high",
    "conc_estimate_factor",
    "conc_estimate_model",
    "conc_estimate_domain",
    "conc_estimate_unit",
];

/// One row of the CSV: its id and the seven `conc_estimate*` cells as written (empty: none).
pub struct Row<'a> {
    id: u32,
    cells: [&'a str; 7],
}

fn bad(field: &str, detail: String) -> Error {
    Error::new("err.semi.table")
        .with("field", field)
        .with("detail", detail)
}

/// The rows of the CSV text, checked against the table: one line per row of the table, each id once, at its m/z, RT and mean area. An empty text is `None`: no standards were given.
pub fn read<'a>(text: &'a str, t: &Aligned) -> Result<Option<Vec<Row<'a>>>> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let head: Vec<&str> = lines
        .next()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .collect();
    let at = |n: &str| head.iter().position(|h| *h == n);
    let (Some(ci), Some(cm)) = (at("id"), at("mz")) else {
        return Err(bad("header", head.join(",")));
    };
    let (Some(cr), Some(ca)) = (at("rt_min"), at("area")) else {
        return Err(bad("header", head.join(",")));
    };
    let areas = crate::flow_semi::row_areas(t);
    let mut seen = vec![false; t.len()];
    let mut cols = [0usize; 7];
    for (k, n) in COLS.iter().enumerate() {
        cols[k] = at(n).ok_or_else(|| bad("header", (*n).to_string()))?;
    }
    let mut out = Vec::new();
    for l in lines {
        let c: Vec<&str> = l.split(',').map(str::trim).collect();
        let id = c.get(ci).and_then(|v| v.parse::<u32>().ok());
        let mz = c.get(cm).and_then(|v| v.parse::<f64>().ok());
        let (Some(id), Some(mz)) = (id, mz) else {
            return Err(bad("row", l.to_string()));
        };
        let r = match t.row_of_id(id) {
            Some(r) if (mz - t.mz[r]).abs() <= 1e-4 => r,
            _ => return Err(bad("row", id.to_string())),
        };
        if std::mem::replace(&mut seen[r], true) {
            return Err(bad("duplicate", id.to_string()));
        }
        // The RT and the area are the ones of this table: a CSV of an older table with the same ids and m/z is refused.
        let rt = c.get(cr).and_then(|v| v.parse::<f64>().ok());
        if !rt.is_some_and(|v| (v - t.rt[r]).abs() <= 1e-4) {
            return Err(bad("rt", id.to_string()));
        }
        let cell = c.get(ca).copied().unwrap_or("");
        let same = match (areas[r], cell.parse::<f64>().ok()) {
            (None, None) => cell.is_empty(),
            (Some(a), Some(b)) => (a - b).abs() <= 1e-6 * a.abs().max(b.abs()),
            _ => false,
        };
        if !same {
            return Err(bad("area", id.to_string()));
        }
        let mut cells = [""; 7];
        for (k, i) in cols.iter().enumerate() {
            cells[k] = c.get(*i).copied().unwrap_or("");
        }
        out.push(Row { id, cells });
    }
    if out.len() != t.len() {
        return Err(bad("rows", out.len().to_string()));
    }
    Ok(Some(out))
}

/// What the slot says of row `id`: `Ok(evidence)`, or `Err(reason)` for an empty (`no_standards`, `no_area`) or na (`is_standard`, `not_estimated`) slot.
pub fn evidence(
    rows: Option<&[Row]>,
    id: u32,
) -> std::result::Result<String, (&'static str, bool)> {
    let Some(rows) = rows else {
        return Err(("no_standards", false));
    };
    let Some(r) = rows.iter().find(|r| r.id == id) else {
        return Err(("not_estimated", true));
    };
    let [est, lo, hi, fac, model, domain, unit] = r.cells;
    if model == "standard" {
        return Err(("is_standard", true));
    }
    let num = |s: &str| s.parse::<f64>().ok().filter(|x| x.is_finite());
    let Some(est) = num(est) else {
        return Err(("no_area", false));
    };
    let mut o = Out::default();
    o.raw("{\"estimate\":")
        .num(est)
        .raw(",\"low\":")
        .opt(num(lo))
        .raw(",\"high\":")
        .opt(num(hi))
        .raw(",\"factor\":")
        .opt(num(fac))
        .raw(",\"model\":")
        .str(model)
        .raw(",\"domain\":")
        .str(domain)
        .raw(",\"unit\":")
        .str(unit)
        .raw(",\"level\":0.9,\"calibrated\":false}");
    Ok(o.0)
}
