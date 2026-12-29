//! The rivals of a row of `annot.level@1`: the other compounds that scored on the same query and why none of them is the name of the row. The reason is read with the source gates
//! of the profile (precursor, score, shared peaks), the same ones the best hit passes through; no rival is ever promoted, and nothing here changes a level.

use super::{field, gate, profile, same, Cand, Evidence};
use crate::sortc::SortC;
use mzlab_core::error::Result;
use mzlab_core::json::{round, Out, Value};

/// The most rivals written for a row.
const MAX: usize = 3;

/// A rival: its hit, ties before display rounding, and failed source gates.
pub struct Rival {
    pub cand: Cand,
    pub failed: Vec<String>,
    pub tied: bool,
}

/// The rivals of `e` in `profile_name`: the best hit of each other compound by score, best first, at most `MAX`.
pub fn rivals_of(e: &Evidence, profile_name: &str, over: &[(&str, f64)]) -> Result<Vec<Rival>> {
    let p = profile(profile_name, over)?;
    let gates = p.get("gates").map(Value::arr).unwrap_or(&[]);
    let score = gates
        .iter()
        .find(|g| g.get("id").and_then(Value::str) == Some("score"))
        .and_then(|g| g.get("field").and_then(Value::str))
        .unwrap_or("ent");
    let mut list: Vec<&Cand> = e
        .cands
        .iter()
        .filter(|c| field(c, score).is_some())
        .collect();
    let at = |c: &Cand| field(c, score).unwrap_or(f64::NAN);
    list.sortc_by(|a, b| at(b).total_cmp(&at(a)));
    let Some(best) = list.first().copied() else {
        return Ok(Vec::new());
    };
    let mut out: Vec<Rival> = Vec::new();
    for c in list.iter().skip(1) {
        if same(best, c) || out.iter().any(|r| same(&r.cand, c)) {
            continue;
        }
        let vals = |f: &str| match f {
            "nScans" | "margin" => None,
            f => field(c, f),
        };
        let failed = gates
            .iter()
            .filter(|g| g.get("role").and_then(Value::str) == Some("source"))
            .map(|g| gate(&p, g, &vals))
            .filter(|g| !g.ok)
            .map(|g| g.id)
            .collect();
        out.push(Rival {
            cand: (*c).clone(),
            tied: at(c) == at(best),
            failed,
        });
        if out.len() == MAX {
            break;
        }
    }
    Ok(out)
}

/// `,"rivals":[{name, entry, score, failed, why}]`, nothing when the row has no rival. `why` is `gates` (a source gate fails) `tie`, or `lower_score`.
pub fn write(out: &mut Out, rivals: &[Rival]) {
    if rivals.is_empty() {
        return;
    }
    out.raw(",\"rivals\":[");
    for (i, r) in rivals.iter().enumerate() {
        out.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(&r.cand.name)
            .raw(",\"entry\":")
            .str(&r.cand.ik)
            .raw(",\"score\":")
            .opt(r.cand.ent.or(r.cand.cos).map(|v| round(v, 4)))
            .raw(",\"failed\":[");
        for (k, id) in r.failed.iter().enumerate() {
            out.raw(if k > 0 { "," } else { "" }).str(id);
        }
        out.raw("],\"why\":")
            .str(if !r.failed.is_empty() {
                "gates"
            } else if r.tied {
                "tie"
            } else {
                "lower_score"
            })
            .raw("}");
    }
    out.raw("]");
}
