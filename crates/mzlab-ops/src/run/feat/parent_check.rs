//! Resolve the parent before generating hypotheses or scoring product links.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::statref::RefOpts;
use mzlab_feat::evid::parent_at::{places, start, Place};
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::table::Aligned;
use mzlab_feat::tp::parent_evidence::{assess, Decision};
use mzlab_feat::tp::{TpRoles, OFFSET_MAX};

/// The other candidates named in the record of a chosen parent, the strongest first.
const NAMED: usize = 5;

/// The parent the run goes on with, and the other comparable candidates it did not take (retention times, minutes, in the order of the choice).
#[derive(Debug)]
pub(super) struct Chosen {
    pub rt: f64,
    pub others: Vec<f64>,
    /// The time came from the user (the card), not from the areas.
    pub given: bool,
}

/// The comparable candidates in the order of the choice: the one nearest the time the user gave, else the one with the largest area at time zero,
/// then the earlier. The same order whatever the order of the rows, so a run chooses the same candidate every time.
fn ranked(t: &Aligned, mut found: Vec<Place>, t0: &[usize], at: Option<f64>) -> Vec<Place> {
    mzlab_core::sortc::slice_by(&mut found, |a, b| {
        let near = |p: &Place| at.map_or(0.0, |rt| (p.rt - rt).abs());
        near(a)
            .total_cmp(&near(b))
            .then(start(t, b.row, t0).total_cmp(&start(t, a.row, t0)))
            .then(a.rt.total_cmp(&b.rt))
    });
    found
}

/// The times of the candidates after the first, each once, at most `NAMED`.
fn others(found: &[Place]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for p in found.iter().skip(1) {
        let first = found[0].rt;
        if (p.rt - first).abs() > 0.005 && out.iter().all(|&o| (o - p.rt).abs() > 0.005) {
            out.push(p.rt);
        }
    }
    out.truncate(NAMED);
    out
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

pub(super) fn resolve(
    table: &[u8],
    ion: f64,
    rt: Option<f64>,
    roles: &TpRoles,
) -> Result<Chosen> {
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
    pick(&t, ion, tol, rt, roles, unit)
}

/// The time of the parent alone (the tests that only look at it).
#[cfg(test)]
fn check(
    t: &Aligned,
    ion: f64,
    tol: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    unit: bool,
) -> Result<f64> {
    pick(t, ion, tol, rt, roles, unit).map(|c| c.rt)
}

fn pick(
    t: &Aligned,
    ion: f64,
    tol: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    unit: bool,
) -> Result<Chosen> {
    let mut evidence_tol = tol;
    let mut found = places(t, ion, tol, rt, &roles.t0);
    // Match the unit-resolution product gate: the broad offset window can
    // include distinct ions. Equal offsets stay comparable candidates.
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
    // Comparable candidates: the run goes on with the first of them and says so; the user picks another by giving its time.
    let found = ranked(t, found, &roles.t0, rt);
    let others = others(&found);
    let candidate = match found.first() {
        None if rt.is_some() && !places(t, ion, tol, None, &roles.t0).is_empty() => {
            return Err(Error::new("err.flow.link.parentRetention"))
        }
        None => return Err(Error::new("err.flow.link.parent").with("mz", ion)),
        Some(p) => p,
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
    Ok(Chosen {
        rt: at,
        others,
        given: rt.is_some(),
    })
}

#[cfg(test)]
#[path = "parent_check_tests.rs"]
mod tests;
