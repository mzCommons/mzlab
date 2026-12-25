//! The MS2 of one row as the feature view shows it: `feature-slots/1` (`slots`) and `row/2` (`row`) read an `ms2links/1` given beside the table and list,
//! per link, the file and the SHA-256 of its source, CE, polarity, precursor, apex RT, scan count, the N-rule parity and who made it (auto or user).
//! Without that input the bytes are those of before. A links file of another table (a row id it lacks, another m/z) is `err.ms2links.table`, never ignored.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use crate::aligned::Aligned;

fn bad(field: &str, detail: String) -> Error {
    Error::new("err.ms2links.table")
        .with("field", field)
        .with("detail", detail)
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64).filter(|x| x.is_finite())
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

/// The row id of a link (`None` when it is not a whole number of 1 or more).
pub(crate) fn row_of(l: &Value) -> Option<u32> {
    num(l, "row")
        .filter(|r| *r >= 1.0 && r.fract() == 0.0 && *r <= f64::from(u32::MAX))
        .map(|r| r as u32)
}

/// The `ms2links/1` text, checked against the table: every link names a row the table has, at its m/z (the file writes it to 5 decimals).
/// An empty text is `None`: no links were given. The values are read where they are written (`evidence`), so nothing is copied.
pub fn read(text: &str, t: &Aligned) -> Result<Option<Value>> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let v = parse(text.as_bytes()).map_err(|_| bad("text", "not JSON".into()))?;
    let schema = self::text(&v, "schema");
    if schema != "ms2links/1" {
        return Err(bad("schema", schema.to_string()));
    }
    // a decisions file has no `links`: it is the input of the step, not its result
    let Some(links) = v.get("links") else {
        return Err(bad("links", "a decisions file".into()));
    };
    for l in links.arr() {
        let r = row_of(l).and_then(|id| t.row_of_id(id));
        let Some(r) = r else {
            return Err(bad("row", num(l, "row").unwrap_or(f64::NAN).to_string()));
        };
        if !num(l, "mz").is_some_and(|mz| (mz - t.mz[r]).abs() <= 1e-4) {
            return Err(bad("mz", num(l, "mz").unwrap_or(f64::NAN).to_string()));
        }
    }
    Ok(Some(v))
}

/// The MS2 evidence of a row: `{file, purity}` of the table, plus `links` (those of row `id`, with the SHA-256 that `files` gives their file) when an
/// `ms2links/1` was given. `false` (nothing written) when the table names no MS2 file and no link holds the row.
pub fn evidence(
    o: &mut Out,
    table: Option<(&str, Option<f64>)>,
    links: Option<&Value>,
    id: u32,
) -> bool {
    let all = links.map_or(&[][..], |v| v.get("links").map_or(&[][..], Value::arr));
    let mine = || all.iter().filter(|l| row_of(l) == Some(id));
    if table.is_none() && mine().next().is_none() {
        return false;
    }
    o.raw("{\"file\":");
    match table {
        Some((f, _)) => o.str(f),
        None => o.raw("null"),
    };
    o.raw(",\"purity\":").opt(table.and_then(|t| t.1));
    if let Some(v) = links {
        let files = v.get("files").map_or(&[][..], Value::arr);
        o.raw(",\"links\":[");
        for (i, l) in mine().enumerate() {
            let file = text(l, "file");
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"file\":")
                .str(file)
                .raw(",\"sha256\":");
            match files
                .iter()
                .find(|f| text(f, "file") == file)
                .and_then(|f| f.get("sha256"))
                .and_then(Value::str)
            {
                Some(s) => o.str(s),
                None => o.raw("null"),
            };
            o.raw(",\"ce\":")
                .opt(num(l, "ce"))
                .raw(",\"polarity\":")
                .opt(num(l, "polarity"));
            o.raw(",\"precursor\":")
                .opt(num(l, "precursor"))
                .raw(",\"apex_rt\":")
                .opt(num(l, "apex_rt"));
            o.raw(",\"n_scans\":")
                .opt(num(l, "n_scans"))
                .raw(",\"ion\":")
                .str(text(l, "ion"));
            o.raw(",\"nominal_mass\":")
                .opt(num(l, "nominal_mass"))
                .raw(",\"n_parity\":")
                .str(text(l, "n_parity"));
            o.raw(",\"by\":").str(text(l, "by")).raw("}");
        }
        o.raw("]");
    }
    o.raw("}");
    true
}
