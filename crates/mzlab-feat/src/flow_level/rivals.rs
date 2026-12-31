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
#[cfg(test)]
pub fn rivals_of(e: &Evidence, profile_name: &str, over: &[(&str, f64)]) -> Result<Vec<Rival>> {
    Ok(rank(e, profile_name, over)?.listed)
}

#[derive(Default)]
pub struct Ranking {
    pub listed: Vec<Rival>,
    pub common_label: Option<String>,
}

pub fn rank(e: &Evidence, profile_name: &str, over: &[(&str, f64)]) -> Result<Ranking> {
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
        return Ok(Ranking::default());
    };
    let common_label = shared(&list, &p, gates, score).or_else(|| supported(best));
    let mut out: Vec<Rival> = Vec::new();
    for c in list.iter().skip(1) {
        if same(best, c) || out.iter().any(|r| same(&r.cand, c)) {
            continue;
        }
        let failed = failures(c, &p, gates);
        out.push(Rival {
            cand: (*c).clone(),
            tied: at(c) == at(best),
            failed,
        });
        if out.len() == MAX {
            break;
        }
    }
    Ok(Ranking {
        listed: out,
        common_label,
    })
}

fn failures(c: &Cand, p: &Value, gates: &[Value]) -> Vec<String> {
    let vals = |f: &str| match f {
        "nScans" | "margin" => None,
        f => field(c, f),
    };
    gates
        .iter()
        .filter(|g| g.get("role").and_then(Value::str) == Some("source"))
        .map(|g| gate(p, g, &vals))
        .filter(|g| !g.ok)
        .map(|g| g.id)
        .collect()
}

/// What an MS2 match alone supports of a lipid name: the chains without their sn position, double-bond position, geometry or configuration, and only the sum
/// composition when no fragment of the spectrum shows the chains. None when the name says no more than that, or is not a lipid shorthand. A passed
/// standard of the user is named by its own path.
fn supported(best: &Cand) -> Option<String> {
    let name = best.name.as_str();
    let label = name
        .contains(':')
        .then(|| crate::import::lipid_structure::common_label(&[name], best.chains))??;
    (label != name).then_some(label)
}

/// Check every tied hit before the display limit, including ties beyond MAX.
fn shared(list: &[&Cand], p: &Value, gates: &[Value], score: &str) -> Option<String> {
    let (&first, rest) = list.split_first()?;
    let top = field(first, score)?;
    if field(rest.first()?, score)? != top
        || !first.name.contains(':')
        || !failures(first, p, gates).is_empty()
    {
        return None;
    }
    let mut names = vec![first.name.as_str()];
    let mut chains = first.chains;
    for &hit in rest {
        if field(hit, score) != Some(top) {
            break;
        }
        if !same(first, hit) && failures(hit, p, gates).is_empty() {
            names.push(&hit.name);
            chains &= hit.chains;
        }
    }
    if names.len() < 2 {
        return None;
    }
    crate::import::lipid_structure::common_label(&names, chains)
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
