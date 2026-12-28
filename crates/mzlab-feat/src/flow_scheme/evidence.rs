//! Optional group-local sidecar. Do not infer positions from a reaction label,
//! a candidate drawing, or the absence of a fragment.
mod mapping;
use super::{read_table, visit_products, Rows, Slice, NO_PARENT};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, write_value, Out, Value};

/// Write one row per visible product, including rows with no incoming arc.
/// The observed difference is between ions relative to the original parent,
/// independent of any neutral composition or intermediate network step.
/// Only the caller that produced this group can associate its local row IDs.
pub fn evidence_json(tp: &[u8]) -> Result<String> {
    let (t, _) = read_table(tp)?;
    if t.tp.is_empty() || t.tp.parent_row == NO_PARENT {
        return Err(Error::new("error.tpNoBlock"));
    }
    let interp = Rows::open(&mut Slice(tp), tp.len() as u64)?
        .ok_or_else(|| Error::new("error.rete.noInterp"))?;
    let parent = t.tp.parent_ion_mz(&t);
    let mut o = Out::default();
    o.raw(r#"{"schema":"tp-evidence/1","parent_row":"#)
        .int(i64::from(t.id(t.tp.parent_row as usize)))
        .raw(r#","rows":["#);
    let mut comma = false;
    visit_products(tp, &interp, &t, |r, doc| {
        let id = t.id(r);
        if comma {
            o.raw(",");
        }
        comma = true;
        row(&mut o, id, t.mz[r] - parent, doc)?;
        Ok(())
    })?;
    o.raw("]}");
    Ok(o.0)
}

fn row(o: &mut Out, id: u32, delta: f64, doc: Option<&Value>) -> Result<()> {
    if let Some(key) = doc.and_then(|d| d.get("id"))
        && key.f64() != Some(f64::from(id))
    {
        return Err(
            Error::new("err.compare.input").with("detail", "interpretation row ID mismatch")
        );
    }
    o.raw(r#"{"id":"#)
        .int(i64::from(id))
        .raw(r#","observed_delta_mz":"#)
        .num(round(delta, 5));
    for (name, key) in [
        ("parent", "parent"),
        ("hypothesis", "change"),
        ("why", "why"),
        ("site", "site"),
    ] {
        o.raw(",").str(name).raw(":");
        write_value(o, doc.and_then(|v| v.get(key)).unwrap_or(&Value::Null));
    }
    o.raw(",\"parent_mapping\":");
    mapping::write(o, doc);
    o.raw("}");
    Ok(())
}
