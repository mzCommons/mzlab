//! `structure` of one row of `tp-evidence/1` (#8984): the level of detail the MS2 of the product supports and where the change can be, from the same engine
//! as the page of the compound (`tp-structures/1` with `detail` and `where`), so a saved run, the CLI and the page say the same. The row is the stored
//! `interp/1` text; the MS2 of the parent is the one the block keeps in its meta. When nothing can be asked, `why` names the case with the words of the page.

use mzlab_core::json::{parse, write_value, Out, Value};

use super::tp_structures::structures_json;

/// What the run knows besides the row.
pub struct Run {
    /// High resolution (a unit-resolution run proposes no structure).
    pub high: bool,
    pub positive: bool,
    /// The MS2 of the parent kept in the meta of the block (`parent.ms2`); `None` for a run written before it was kept.
    pub parent_ms2: Option<Vec<(f64, f64)>>,
}

/// `[(m/z, relative intensity)]` of a stored spectrum `{"mz": [...], "rel": [...]}`.
pub fn spectrum(v: Option<&Value>) -> Vec<(f64, f64)> {
    let list = |k: &str| -> Vec<f64> {
        v.and_then(|s| s.get(k))
            .map(|a| a.arr().iter().filter_map(Value::f64).collect())
            .unwrap_or_default()
    };
    list("mz").into_iter().zip(list("rel")).collect()
}

/// The case when nothing can be asked: `unit`, `parent`, `formula`, `ion`, `ms2`. The same words as `flow-button-structures.js`.
fn never(run: &Run, doc: &Value, peaks: &[(f64, f64)]) -> Option<&'static str> {
    let change = doc.get("change").filter(|c| !c.is_null());
    let smiles = doc.get("parent").and_then(|p| p.get("smiles"));
    if !run.high {
        return Some("unit");
    }
    if smiles.and_then(Value::str).is_none_or(str::is_empty) {
        return Some("parent");
    }
    if change
        .and_then(|c| c.get("neutral_formula"))
        .and_then(Value::str)
        .is_none_or(str::is_empty)
    {
        return Some("formula");
    }
    // the MS2 of a row read on another ion of its family is not the one of this ion
    if change.is_some_and(|c| c.get("on").is_some()) {
        return Some("ion");
    }
    peaks.is_empty().then_some("ms2")
}

fn request(doc: &Value, run: &Run, peaks: &[(f64, f64)]) -> String {
    let list = |p: &[(f64, f64)]| -> Vec<Vec<f64>> { p.iter().map(|&(a, b)| vec![a, b]).collect() };
    let mut o = Out::default();
    o.raw("{\"smiles\":")
        .str(
            doc.get("parent")
                .and_then(|p| p.get("smiles"))
                .and_then(Value::str)
                .unwrap_or(""),
        )
        .raw(",\"product\":")
        .str(
            doc.get("change")
                .and_then(|c| c.get("neutral_formula"))
                .and_then(Value::str)
                .unwrap_or(""),
        )
        .raw(",\"ms2\":[");
    for (k, row) in list(peaks).iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).floats(row);
    }
    o.raw("],\"parent_ms2\":[");
    for (k, row) in list(run.parent_ms2.as_deref().unwrap_or_default())
        .iter()
        .enumerate()
    {
        o.raw(if k > 0 { "," } else { "" }).floats(row);
    }
    o.raw("],\"positive\":")
        .raw(if run.positive { "true" } else { "false" })
        .raw(",\"resolution\":\"high\",\"hypothesis\":true,\"detail\":true,\"where\":true}");
    o.0
}

/// The value of `structure` for the row `doc`, or `None` without a row text (the row was not interpreted): `{"status":"computed","level",
/// "parent_ms2","detail","where"}` or `{"status":"not_computed","why"}`. `parent_ms2` says whether the MS2 of the parent was there to compare with.
pub fn structure_json(o: &mut Out, doc: Option<&Value>, run: &Run) {
    let Some(doc) = doc else {
        o.raw("null");
        return;
    };
    let peaks = spectrum(doc.get("ms2").and_then(|m| m.get("consensus")));
    if let Some(why) = never(run, doc, &peaks) {
        o.raw("{\"status\":\"not_computed\",\"why\":")
            .str(why)
            .raw("}");
        return;
    }
    let said = structures_json(&request(doc, run, &peaks))
        .ok()
        .and_then(|t| parse(t.as_bytes()).ok());
    let Some(said) = said else {
        o.raw("{\"status\":\"not_computed\",\"why\":\"failed\"}");
        return;
    };
    let level = said
        .get("detail")
        .and_then(|d| d.get("level"))
        .and_then(Value::str)
        .unwrap_or("none");
    o.raw("{\"status\":\"computed\",\"level\":")
        .str(level)
        .raw(",\"parent_ms2\":")
        .raw(if run.parent_ms2.as_ref().is_some_and(|p| !p.is_empty()) {
            "true"
        } else {
            "false"
        });
    for key in ["detail", "where"] {
        o.raw(",").str(key).raw(":");
        write_value(o, said.get(key).unwrap_or(&Value::Null));
    }
    o.raw("}");
}

#[cfg(test)]
#[path = "tp_row_tests.rs"]
mod tests;
