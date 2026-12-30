//! Resolve the parent before generating hypotheses or scoring product links.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::statref::RefOpts;
use mzlab_feat::evid::parent_at::{places, start, Place};
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::table::Aligned;
use mzlab_feat::tp::parent_evidence::{assess, Decision};
use mzlab_feat::tp::{TpRoles, OFFSET_MAX};

/// Retention times named in the message of an ambiguous parent, the strongest first.
const NAMED: usize = 5;

/// The refusal of comparable candidates, with their retention times: the one of the parent goes in its card.
fn ambiguous(t: &Aligned, mut found: Vec<Place>, t0: &[usize]) -> Error {
    mzlab_core::sortc::slice_by(&mut found, |a, b| {
        start(t, b.row, t0)
            .total_cmp(&start(t, a.row, t0))
            .then(a.rt.total_cmp(&b.rt))
    });
    let mut rts: Vec<String> = found.iter().map(|p| format!("{:.2}", p.rt)).collect();
    if rts.len() > NAMED {
        rts.truncate(NAMED);
        rts.push("...".into());
    }
    Error::new("err.flow.link.parentAmbiguous").with("rts", rts.join(", "))
}

/// The retention time of the parent when the file does not say it: the strongest row of the table with its ion within 5 ppm (on a unit-resolution
/// table, within the offset the low-resolution Dig accepts for the parent, `OFFSET_MAX` Da) among the best places (`parent_at::places`: in the files `t0`
/// first, and as a member of the row of its own fragment when no row has it as reference ion).
fn strongest(t: &Aligned, mz: f64, tol: f64, t0: &[usize]) -> Result<f64> {
    let total = |r: usize| -> f64 { (0..t.n_files).filter_map(|k| t.measured(r, k)).sum() };
    let best = places(t, mz, tol, None, t0)
        .into_iter()
        .max_by(|a, b| total(a.row).total_cmp(&total(b.row)));
    best.map(|p| p.rt)
        .ok_or_else(|| Error::new("err.flow.link.parent").with("mz", mz))
}

pub(super) fn resolve(table: &[u8], ion: f64, rt: Option<f64>, roles: &TpRoles) -> Result<f64> {
    let (t, meta) = read_table_from(&mut Slice(table), table.len() as u64)?;
    let unit = meta
        .get("recipe")
        .and_then(Value::str)
        .is_some_and(mzlab_feat::recipe::is_unit_text);
    let tol = if unit { OFFSET_MAX } else { ion * 5e-6 };
    // A baseline-only lookup estimates retention from the strongest row.
    // In a treatment series, intensity resolves competing parents only when the others are traces of one (`places`).
    let rt = match rt {
        None if roles.treated.is_empty() => Some(strongest(&t, ion, tol, &roles.t0)?),
        other => other,
    };
    check(&t, ion, tol, rt, roles, unit)
}

fn check(
    t: &Aligned,
    ion: f64,
    tol: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    unit: bool,
) -> Result<f64> {
    let mut evidence_tol = tol;
    let mut found = places(t, ion, tol, rt, &roles.t0);
    // Match the unit-resolution product gate: the broad offset window can
    // include distinct ions. Equal offsets still require a user choice.
    if unit && found.len() > 1 {
        let offset = |p: &mzlab_feat::evid::parent_at::Place| {
            (p.member_mz.unwrap_or(t.mz[p.row]) - ion).abs()
        };
        let nearest = found.iter().map(offset).fold(f64::INFINITY, f64::min);
        found.retain(|p| offset(p) == nearest);
        // Keep the same mass window for the control check so a discarded ion
        // cannot turn a resolved parent back into an ambiguous one.
        evidence_tol = nearest;
    }
    let candidate = match found.as_slice() {
        [] if rt.is_some() && !places(t, ion, tol, None, &roles.t0).is_empty() => {
            return Err(Error::new("err.flow.link.parentRetention"))
        }
        [] => return Err(Error::new("err.flow.link.parent").with("mz", ion)),
        [p] => p,
        _ => return Err(ambiguous(t, found, &roles.t0)),
    };
    let at = rt.unwrap_or(candidate.rt);
    // A family member has no independent area trace. Do not use the
    // representative's curve to reject it, or pool independent conditions.
    if candidate.member_mz.is_none() && roles.conditions.len() <= 1 && !roles.t0.is_empty() {
        let evidence = assess(t, roles, ion, evidence_tol, at, RefOpts::default().drop);
        match evidence.decision {
            Decision::BlankDominated => return Err(Error::new("err.flow.link.parentBlank")),
            Decision::Flat => return Err(Error::new("err.flow.link.parentFlat")),
            _ => {}
        }
    }
    Ok(at)
}

#[cfg(test)]
#[path = "parent_check_tests.rs"]
mod tests;
