//! Removal for one explicitly selected analyte. No phase is inferred from a legacy dark time.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Initial,
    Adsorption,
    Adsorbed,
    Light,
    ParallelDark,
    Blank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis<'a> {
    Concentration(&'a str),
    RelativeSignal,
}

#[derive(Debug, Clone, Copy)]
pub struct Observation<'a> {
    pub id: &'a str,
    pub reactor: &'a str,
    pub phase: Phase,
    pub adsorption_min: Option<f64>,
    pub irradiation_min: Option<f64>,
    pub basis: Basis<'a>,
    pub measured: Option<f64>,
    pub reconstructed: bool,
    pub reinjection: bool,
}

/// Percentages refer to measured endpoints. Negative removal indicates an increase.
#[derive(Debug, PartialEq)]
pub struct Removal<'a> {
    pub baseline: &'a str,
    pub endpoint: &'a str,
    pub basis: Basis<'a>,
    pub percent: f64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report<'a> {
    pub apparent_adsorption: Option<Removal<'a>>,
    pub light_removal: Option<Removal<'a>>,
    pub total_removal: Option<Removal<'a>>,
}

fn removal<'a>(start: Observation<'a>, end: Observation<'a>) -> Option<Removal<'a>> {
    if start.basis != end.basis
        || matches!(start.basis, Basis::Concentration(u) if u.trim().is_empty())
    {
        return None;
    }
    let (a, b) = (start.measured?, end.measured?);
    let percent = (a - b) / a * 100.0;
    (a > 0.0 && b >= 0.0 && percent.is_finite()).then_some(Removal {
        baseline: start.id,
        endpoint: end.id,
        basis: start.basis,
        percent,
    })
}

/// Return one report per input row. Ambiguous baselines are never chosen by input order.
/// Missing light endpoints cannot turn dark-only loss into a light-phase result.
pub fn reports<'a>(rows: &[Observation<'a>]) -> Vec<Report<'a>> {
    let mut endpoints = BTreeMap::new();
    let eligible = |r: &Observation<'_>| {
        !r.reinjection
            && !r.reconstructed
            && !r.reactor.trim().is_empty()
            && !r.id.trim().is_empty()
    };
    for &r in rows.iter().filter(|r| eligible(r)) {
        if matches!(r.phase, Phase::Initial | Phase::Adsorbed) {
            endpoints
                .entry((r.reactor, r.phase == Phase::Initial))
                .and_modify(|v| *v = None)
                .or_insert(Some(r));
        }
    }
    rows.iter()
        .map(|&r| {
            let mut report = Report::default();
            if !eligible(&r) {
                return report;
            }
            let initial = endpoints.get(&(r.reactor, true)).copied().flatten();
            let adsorbed = endpoints.get(&(r.reactor, false)).copied().flatten();
            match r.phase {
                Phase::Adsorbed if adsorbed.is_some() => {
                    report.apparent_adsorption = initial.and_then(|a| removal(a, r));
                }
                Phase::Light if r.irradiation_min.is_some_and(|t| t.is_finite() && t >= 0.0) => {
                    report.light_removal = adsorbed.and_then(|a| removal(a, r));
                    report.total_removal = initial.and_then(|a| removal(a, r));
                }
                _ => {}
            }
            report
        })
        .collect()
}

#[cfg(test)]
#[path = "photocatalysis_tests.rs"]
mod tests;
