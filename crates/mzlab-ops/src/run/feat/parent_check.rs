//! Resolve the parent before generating hypotheses or scoring product links.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::statref::RefOpts;
use mzlab_feat::evid::parent_at::HYPOTHESIS_RT;
use mzlab_feat::evid::parent_at::{places, start, Place};
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::table::{Aligned, Cell};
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
    /// The time of the user, when it fits no row on the aligned axis and fits the peak as recorded in a file: `rt` is then the aligned time of that row.
    pub raw: Option<f64>,
    /// With a calibration uncertainty given: the mass errors of the candidates against it.
    pub mass: Option<Mass>,
}

/// What the mass calibration uncertainty (ppm) says of the candidates: the error of the chosen one and of each other, in ppm and in the order of `Chosen::others`.
#[derive(Debug, PartialEq)]
pub(super) struct Mass {
    pub unc: f64,
    /// Where the uncertainty comes from: `given` (the step) or `calibration` (the check of the files of the run).
    pub from: &'static str,
    pub ppm: f64,
    pub others: Vec<f64>,
}

pub(super) const GIVEN: &str = "given";
const CALIBRATION: &str = "calibration";

/// The ppm window of the parent when nothing is known of the calibration of the files.
const WINDOW_PPM: f64 = 5.0;

/// The uncertainty that counts: finite and not negative (an empty or wrong value is no uncertainty), and only for a table of ions at high resolution.
fn usable(unc: Option<f64>) -> Option<f64> {
    unc.filter(|u| u.is_finite() && *u >= 0.0)
}

/// The mass error of a candidate against the ion asked for, in ppm.
fn error_ppm(t: &Aligned, p: &Place, ion: f64) -> f64 {
    (p.member_mz.unwrap_or(t.mz[p.row]) - ion) / ion * 1e6
}

/// The candidates whose peak, on the time axis of a file before the alignment, is within the window of `at`, the nearest first. Only the files of time zero
/// say it: a treated file can hold a product of the same mass. A member of a family is left out, because the cells of its row have the times of another ion.
fn as_recorded(t: &Aligned, found: Vec<Place>, t0: &[usize], at: f64) -> Vec<Place> {
    let off = |p: &Place| {
        let cells = t0.iter().filter(|&&k| k < t.n_files);
        cells
            .filter(|&&k| matches!(t.look(p.row, k), Cell::Detected(_)))
            .filter_map(|&k| t.apex_rt.get(p.row * t.n_files + k))
            .map(|&rt| (f64::from(rt) - at).abs())
            .fold(f64::INFINITY, f64::min)
    };
    let mut near: Vec<(f64, Place)> = found
        .into_iter()
        .filter(|p| p.member_mz.is_none())
        .map(|p| (off(&p), p))
        .filter(|x| x.0 <= HYPOTHESIS_RT)
        .collect();
    mzlab_core::sortc::slice_by(&mut near, |a, b| {
        a.0.total_cmp(&b.0).then(a.1.rt.total_cmp(&b.1.rt))
    });
    near.into_iter().map(|x| x.1).collect()
}

/// The comparable candidates in the order of the choice: the one nearest the time the user gave, else those whose mass error is within the calibration
/// uncertainty (when it is given), then the one with the largest area at time zero, then the earlier. The same order whatever the order of the rows, so a
/// run chooses the same candidate every time.
fn ranked(
    t: &Aligned,
    mut found: Vec<Place>,
    t0: &[usize],
    at: Option<f64>,
    fit: Option<(f64, f64)>,
) -> Vec<Place> {
    mzlab_core::sortc::slice_by(&mut found, |a, b| {
        let near = |p: &Place| at.map_or(0.0, |rt| (p.rt - rt).abs());
        let beyond = |p: &Place| fit.is_some_and(|(ion, u)| error_ppm(t, p, ion).abs() > u);
        near(a)
            .total_cmp(&near(b))
            .then(beyond(a).cmp(&beyond(b)))
            .then(start(t, b.row, t0).total_cmp(&start(t, a.row, t0)))
            .then(a.rt.total_cmp(&b.rt))
    });
    found
}

/// The places of the candidates after the first, each time once, at most `NAMED`.
fn others(found: &[Place]) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for p in found.iter().skip(1) {
        let first = found[0].rt;
        if (p.rt - first).abs() > 0.005 && out.iter().all(|o| (o.rt - p.rt).abs() > 0.005) {
            out.push(*p);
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

/// The parent of a link in the aligned table `table`. `unc` is the mass calibration uncertainty of the files in ppm, when the plan says it: a window wider than
/// 5 ppm follows it, and among comparable rows those within it come first (a table at unit resolution has no ppm window, so it does not read it).
pub(super) fn resolve(
    table: &[u8],
    ion: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    unc: Option<f64>,
) -> Result<Chosen> {
    let (t, meta) = read_table_from(&mut Slice(table), table.len() as u64)?;
    let unit = meta
        .get("recipe")
        .and_then(Value::str)
        .is_some_and(mzlab_feat::recipe::is_unit_text);
    let unc = usable(unc).filter(|_| !unit);
    let tol = if unit {
        OFFSET_MAX
    } else {
        ion * 1e-6 * unc.map_or(WINDOW_PPM, |u| u.max(WINDOW_PPM))
    };
    // A baseline-only lookup estimates retention from the strongest row.
    // In a treatment series, intensity resolves competing parents only when the others are traces of one (`places`).
    let rt = match rt {
        None if roles.treated.is_empty() => Some(strongest(&t, ion, tol, &roles.t0)?),
        other => other,
    };
    pick(&t, ion, tol, rt, roles, (unit, unc))
}

/// `resolve` for a link: the uncertainty the step gives, else, when the choice can depend on it (more than one comparable row, or none within 5 ppm), the tolerance
/// of the calibration check of the files of the run (`massacc::tolerance`, a list of reference ions in `lists`; empty: none). Without a trustworthy check, or when
/// the run with it fails where the one without it did not, the answer is the one of `resolve` alone.
pub(super) fn resolve_in<I: mzlab_core::idxread::ReadAt>(
    table: &[u8],
    ion: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    (given, lists): (Option<f64>, &[u8]),
    (files, open): (
        usize,
        &mut dyn FnMut(usize) -> Result<mzlab_core::idxread::Index<I>>,
    ),
) -> Result<Chosen> {
    let first = resolve(table, ion, rt, roles, given);
    let undecided = match &first {
        Ok(c) => !c.others.is_empty(),
        Err(e) => e.key == "err.flow.link.parent",
    };
    if given.is_some() || !undecided {
        return first;
    }
    let Some(t) = mzlab_feat::massacc::tolerance::tolerance(open, files, lists)
        .ok()
        .flatten()
    else {
        return first;
    };
    match (resolve(table, ion, rt, roles, Some(t.ppm)), first) {
        (Ok(mut c), _) => {
            if let Some(m) = c.mass.as_mut() {
                m.from = CALIBRATION;
            }
            Ok(c)
        }
        (Err(_), Ok(c)) => Ok(c),
        (Err(e), Err(_)) => Err(e),
    }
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
    pick(t, ion, tol, rt, roles, (unit, None)).map(|c| c.rt)
}

fn pick(
    t: &Aligned,
    ion: f64,
    tol: f64,
    rt: Option<f64>,
    roles: &TpRoles,
    (unit, unc): (bool, Option<f64>),
) -> Result<Chosen> {
    let mut evidence_tol = tol;
    let mut found = places(t, ion, tol, rt, &roles.t0);
    // A time read in a raw file can be outside the window once the runs are aligned: look for it on the axis of the files, and go on with the aligned time.
    let mut raw = None;
    if let (true, Some(at)) = (found.is_empty(), rt) {
        found = as_recorded(t, places(t, ion, tol, None, &roles.t0), &roles.t0, at);
        raw = (!found.is_empty()).then_some(at);
    }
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
    let fit = unc.map(|u| (ion, u));
    let found = match raw {
        Some(_) => found,
        None => ranked(t, found, &roles.t0, rt, fit),
    };
    let named = others(&found);
    let others: Vec<f64> = named.iter().map(|p| p.rt).collect();
    let candidate = match found.first() {
        None if rt.is_some() && !places(t, ion, tol, None, &roles.t0).is_empty() => {
            return Err(Error::new("err.flow.link.parentRetention"))
        }
        None => return Err(Error::new("err.flow.link.parent").with("mz", ion)),
        Some(p) => p,
    };
    let at = match raw {
        Some(_) => candidate.rt,
        None => rt.unwrap_or(candidate.rt),
    };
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
    let mass = unc.map(|unc| Mass {
        unc,
        from: GIVEN,
        ppm: error_ppm(t, candidate, ion),
        others: named.iter().map(|p| error_ppm(t, p, ion)).collect(),
    });
    Ok(Chosen {
        rt: at,
        others,
        given: rt.is_some(),
        raw,
        mass,
    })
}

#[cfg(test)]
#[path = "parent_check_tests.rs"]
mod tests;
