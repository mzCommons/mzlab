//! Inspect the parent independently of product counts and fits.
//! A series can lose its parent before the first treated measurement.

use super::TpRoles;
use crate::evid::parent_at::places;
use crate::table::{Aligned, Cell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Missing,
    IncompatibleRetention,
    Ambiguous,
    NoObservedBaseline,
    BlankDominated,
    NoObservedTreatment,
    /// Only part of the treatment series has directly observed, timed measurements.
    IncompleteTreatment,
    Flat,
    /// Evidence for a drop, not proof of identity or a fitted rate.
    Decline,
    NoDecline,
}

#[derive(Debug, PartialEq)]
pub struct Assessment {
    pub decision: Decision,
    /// Rows matching the window, retained for inspection even on abstention.
    pub rows: Vec<usize>,
    pub baseline: Option<f64>,
    pub blank: Option<f64>,
    pub treated: Vec<(usize, Cell)>,
}

// A stale role can otherwise index the next row in the flat cell array.
fn measurement(t: &Aligned, row: usize, file: usize) -> Cell {
    if file < t.n_files {
        t.look(row, file)
    } else {
        Cell::NotMeasured
    }
}

fn observed(t: &Aligned, row: usize, files: &[usize]) -> Option<f64> {
    files
        .iter()
        .filter_map(|&f| match measurement(t, row, f) {
            Cell::Detected(a) => Some(a),
            _ => None,
        })
        .reduce(f64::max)
}

/// Use one condition at a time. Only detected blanks can contradict an
/// observed baseline. No area is imputed for a missing or unmeasured peak.
pub fn assess(
    t: &Aligned,
    roles: &TpRoles,
    ion: f64,
    tolerance: f64,
    rt: f64,
    drop: f64,
) -> Assessment {
    let candidates = places(t, ion, tolerance, Some(rt), &roles.t0);
    let mut result = Assessment {
        decision: Decision::Missing,
        rows: candidates.iter().map(|p| p.row).collect(),
        baseline: None,
        blank: None,
        treated: Vec::new(),
    };
    match candidates.as_slice() {
        [] => {
            result.rows = places(t, ion, tolerance, None, &roles.t0)
                .iter()
                .map(|p| p.row)
                .collect();
            if !result.rows.is_empty() {
                result.decision = Decision::IncompatibleRetention;
            }
        }
        [p] => {
            result.baseline = observed(t, p.row, &roles.t0);
            result.blank = observed(t, p.row, &roles.blank);
            result.treated = roles
                .treated
                .iter()
                .map(|&f| (f, measurement(t, p.row, f)))
                .collect();
            result.decision = curve(&result, roles, drop);
        }
        _ => result.decision = Decision::Ambiguous,
    }
    result
}

fn curve(a: &Assessment, roles: &TpRoles, drop: f64) -> Decision {
    let Some(start) = a.baseline else {
        return Decision::NoObservedBaseline;
    };
    if a.blank.is_some_and(|b| b >= start) {
        return Decision::BlankDominated;
    }
    let detected = a.treated.iter().filter_map(|(f, cell)| {
        let time = *roles.minutes.get(*f)?;
        match cell {
            Cell::Detected(v) if time.is_finite() && time > 0.0 => Some((time, *v)),
            _ => None,
        }
    });
    let Some(last) = detected.clone().map(|(time, _)| time).reduce(f64::max) else {
        return Decision::NoObservedTreatment;
    };
    // A partial trace cannot establish a flat series or a decline at the final time.
    if detected.clone().count() != a.treated.len() {
        return Decision::IncompleteTreatment;
    }
    if detected.clone().all(|(_, v)| v == start) {
        return Decision::Flat;
    }
    let (sum, n) = detected
        .filter(|(time, _)| *time == last)
        .fold((0.0, 0.0), |(sum, n), (_, v)| (sum + v, n + 1.0));
    if (0.0..1.0).contains(&drop) && sum / n <= drop * start {
        Decision::Decline
    } else {
        Decision::NoDecline
    }
}

#[cfg(test)]
#[path = "parent_evidence_tests.rs"]
mod tests;
