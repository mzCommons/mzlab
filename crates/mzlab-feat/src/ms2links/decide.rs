//! The manual decisions of `ms2links/1`: link (attach the MS2 of a file to a row by hand) and unlink (take an automatic link away). Read from the
//! `decisions` array of an earlier `ms2links/1` or of a decisions file, and appended by `decide_text` (`mzlab-cli ms2links decide`, the page), always
//! with the actor `user`, so no change of a link is silent.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

/// One decision of the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    /// `link` or `unlink`.
    pub op: String,
    /// Row id of the table (1-based, as the table numbers its rows).
    pub row: i64,
    pub file: String,
    pub precursor: f64,
    /// `None`: every CE of the file.
    pub ce: Option<f64>,
    /// Centre of the RT window of a link; `None`: the peak of the row and the window around its RT.
    pub rt: Option<f64>,
    pub note: String,
}

fn bad(what: &str, detail: String) -> Error {
    Error::new("err.ms2links.decision")
        .with("field", what)
        .with("detail", detail)
}

fn one(v: &Value) -> Result<Decision> {
    let text = |k: &str| v.get(k).and_then(Value::str).map(str::to_string);
    let num = |k: &str| {
        v.get(k).filter(|x| !x.is_null()).map(|x| {
            x.f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| bad(k, mzlab_core::flow::value_text(x)))
        })
    };
    let op = text("op")
        .filter(|o| o == "link" || o == "unlink")
        .ok_or_else(|| bad("op", text("op").unwrap_or_default()))?;
    let row = num("row")
        .transpose()?
        .filter(|r| *r >= 1.0 && r.fract() == 0.0)
        .ok_or_else(|| bad("row", String::new()))? as i64;
    let file = text("file")
        .filter(|f| !f.is_empty())
        .ok_or_else(|| bad("file", String::new()))?;
    let precursor = num("precursor")
        .transpose()?
        .filter(|p| *p > 0.0)
        .ok_or_else(|| bad("precursor", String::new()))?;
    Ok(Decision {
        op,
        row,
        file,
        precursor,
        ce: num("ce").transpose()?,
        rt: num("rt").transpose()?,
        note: text("note").unwrap_or_default(),
    })
}

/// The decisions of a text: the `decisions` array of an object, or nothing for an empty text.
pub fn read(b: &[u8]) -> Result<Vec<Decision>> {
    if b.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    let v = parse(b).map_err(|_| bad("text", "not JSON".into()))?;
    if v.get("schema")
        .and_then(Value::str)
        .is_some_and(|s| s != "ms2links/1")
    {
        return Err(bad(
            "schema",
            v.get("schema")
                .and_then(Value::str)
                .unwrap_or("")
                .to_string(),
        ));
    }
    v.get("decisions")
        .map(|d| d.arr().iter().map(one).collect())
        .unwrap_or(Ok(Vec::new()))
}

/// One decision as JSON, the shape `read` takes back.
pub(crate) fn write(o: &mut Out, d: &Decision) {
    o.raw("{\"op\":")
        .str(&d.op)
        .raw(",\"row\":")
        .int(d.row)
        .raw(",\"file\":")
        .str(&d.file);
    o.raw(",\"precursor\":")
        .num(d.precursor)
        .raw(",\"ce\":")
        .opt(d.ce)
        .raw(",\"rt\":")
        .opt(d.rt);
    o.raw(",\"actor\":\"user\",\"note\":").str(&d.note).raw("}");
}

/// The decisions file after one more decision: `{"schema":"ms2links/1","decisions":[...]}` with the earlier decisions of `before` (an `ms2links/1`
/// result or a decisions file, empty for none) and `decision` (a JSON object: `op`, `row`, `file`, `precursor`, optional `ce`, `rt`, `note`) last.
pub fn decide_text(before: &[u8], decision: &[u8]) -> Result<String> {
    let mut all = read(before)?;
    all.push(one(
        &parse(decision).map_err(|_| bad("decision", "not JSON".into()))?
    )?);
    let mut o = Out::default();
    o.raw("{\"schema\":\"ms2links/1\",\"decisions\":[");
    for (i, d) in all.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        write(&mut o, d);
    }
    o.raw("]}\n");
    Ok(o.0)
}
