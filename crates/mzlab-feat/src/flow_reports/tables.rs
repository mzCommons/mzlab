//! The extra tables of a request. Groups of a run (a triple quadrupole and a high-resolution one) keep a table each.
//! They are never merged: a report that compares them names the table of each method.
use super::input::{project, Prepared};
use super::*;
use mzlab_core::sortc;

pub(super) fn add(p: &mut Prepared, req: &Value, prov: &str) -> Result<()> {
    let Some(tables) = req.get("tables") else {
        return Ok(());
    };
    if !matches!(tables, Value::Obj(_)) {
        return Err(bad());
    }
    let mut all: Vec<_> = tables.entries().iter().collect();
    sortc::slice_by(&mut all, |a, b| a.0.cmp(&b.0));
    if all.windows(2).any(|w| w[0].0 == w[1].0) || all.iter().any(|t| t.0.trim().is_empty()) {
        return Err(bad());
    }
    let mut o = Out::default();
    let (mut common, mut incomplete) = (p.available.clone(), false);
    for (i, (name, t)) in all.into_iter().enumerate() {
        validate::filenames(array(field(t, "samples")?, "samples")?)?;
        validate::filenames(array(field(t, "attrib")?, "files")?)?;
        let one = project(t, prov)?;
        comma(&mut o, i);
        o.str(name).raw(":").raw(&one.json);
        common.retain(|k| one.available.contains(k));
        incomplete |= one.incomplete || !one.usable;
    }
    if !o.0.is_empty() {
        p.sources.push(("tables", sha256_hex(o.0.as_bytes())));
        p.json.pop();
        p.json.push_str(r#","tables":{"#);
        p.json.push_str(&o.0);
        p.json.push_str("}}");
        p.tables = Some((common, incomplete));
    }
    Ok(())
}
