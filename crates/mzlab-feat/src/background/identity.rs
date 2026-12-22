//! The isobaric guard of `table.background`: at 5 ppm an analyte can share its m/z with a listed ion. A row that `annot.level` names (`annot/1`: levels 1, 2 and 3,
//! the last one from a target or suspect list) shows both names, and a level 1 or 2 is never overridden: the tag goes back to `mass` when only a series
//! or a constant area raised it. A blank fold stays, because it was measured on the row itself.

use super::Hit;
use crate::aligned::Aligned;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use std::collections::HashMap;

/// The name and the level `annot.level` gave to a row.
pub struct Identity {
    pub name: String,
    pub level: String,
}

/// `row id -> identity` of an `annot/1` text: the named rows of level 1, 2 or 3.
fn read(text: &[u8]) -> Result<HashMap<i64, Identity>> {
    let bad = || Error::new("error.badStatInput").with("detail", "annot/1");
    let doc = parse(text).map_err(|_| bad())?;
    if doc.get("format").and_then(Value::str) != Some("annot/1") {
        return Err(bad());
    }
    let mut out = HashMap::new();
    for r in doc.get("rows").ok_or_else(bad)?.arr() {
        let s = |k: &str| r.get(k).and_then(Value::str).unwrap_or("");
        let (Ok(id), name, level) = (s("id").parse::<i64>(), s("name"), s("level")) else {
            continue;
        };
        if !name.is_empty() && level.starts_with(['1', '2', '3']) {
            let (name, level) = (name.to_string(), level.to_string());
            out.insert(id, Identity { name, level });
        }
    }
    Ok(out)
}

/// Back to the level of the m/z alone when only a series or a constant area raised the level of a row with an identity of its own.
pub(super) fn lower(h: &mut Hit) {
    if h.level == "mass+series" || h.constant {
        h.level = h.plain;
        h.constant = false;
        h.reason
            .push_str("; the identity is not overridden: level of the m/z alone");
    }
}

pub fn apply(t: &Aligned, levels: &[u8], hits: &mut [Hit]) -> Result<()> {
    let mut known = read(levels)?;
    for h in hits {
        let Some(i) = known.remove(&i64::from(t.id(h.row))) else {
            continue;
        };
        h.reason.push_str(&format!(
            "; also named {} (level {}): both are shown",
            i.name, i.level
        ));
        if !i.level.starts_with('3') && !h.level.is_empty() {
            lower(h);
        }
        h.identity = Some(i);
    }
    Ok(())
}
