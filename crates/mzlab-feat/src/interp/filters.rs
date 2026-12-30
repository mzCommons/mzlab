//! The registry of filters `filtri/1`: F1-F4 are read from the `.mzfeat` (quality, isotopes, controls, in-source fragments), F5 is the mass error of
//! the formula against the calibration of the file. A filter hides a row with a reason, it never deletes one; each row carries the first filter that
//! hid it. Used by `interp::build`.

use crate::finder_base::series::Hyp;
use crate::rowmeta::f1_audit::{compare, Comparison, Observation};
use crate::tp::{ST_CONTROL, ST_ISF, ST_PARENT, ST_TP, ST_UNEXPLAINED};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: &str = "filtri/1";
/// Floor and ceiling of the tolerance of a formula, ppm.
pub const TOL_MIN: f64 = 3.0;
pub const TOL_MAX: f64 = 5.0;

/// Static description of a filter: id, name (English, shown in Tabui) and why.
pub const STAGES: [(&str, &str, &str); 5] = [
    ("F1", "Peak quality", "Shape, signal-to-noise or number of points of the peak are below the thresholds of the recipe."),
    ("F2", "Isotopologue", "The ion is an isotopologue of another row, not a molecule of its own."),
    ("F3", "Control level", "The ion is as strong in the controls (dark, t0, blank) as in the treated samples."),
    ("F4", "In-source fragment or adduct", "The ion follows the parent at a constant ratio, so it is a fragment or adduct made in the source."),
    ("F5", "Mass error", "The error of the formula against the calibration of the file is larger than the tolerance of that file."),
];

/// What the filters read of a row.
#[derive(Debug, Clone, Copy, Default)]
pub struct RowFacts {
    /// `RowMeta::qreason` is not zero.
    pub bad_quality: bool,
    /// A non-first member of an isotope group.
    pub isotope: bool,
    /// `tp/2` status of the row.
    pub tp_status: u8,
    /// The error of the formula is beyond the tolerance of the file (set by `build`; false when it was not measured).
    pub mass_error: bool,
}

/// The facts of every row of the table that the filters read.
pub fn row_facts(t: &crate::table::Aligned) -> Vec<RowFacts> {
    let mut first: std::collections::HashMap<u32, usize> = Default::default();
    if !t.iso.is_empty() {
        for (r, &g) in t.iso.group.iter().enumerate() {
            if g != 0 {
                first.entry(g).or_insert(r);
            }
        }
    }
    (0..t.len())
        .map(|r| RowFacts {
            bad_quality: !t.meta.is_empty()
                && t.meta.get(r).qreason & !crate::quality::REASON_NOTES != 0,
            isotope: !t.iso.is_empty() && t.iso.group[r] != 0 && first[&t.iso.group[r]] != r,
            // a table that never went through the product steps has no status: every row counts as in the view (status 0)
            tp_status: t.tp.status.get(r).copied().unwrap_or(0),
            mass_error: false,
        })
        .collect()
}

/// The first filter that hides the row, 0-based index into `STAGES`; `None` = the row passes.
pub fn first_hidden(f: &RowFacts) -> Option<usize> {
    if f.bad_quality {
        Some(0)
    } else if f.isotope {
        Some(1)
    } else if f.tp_status == ST_CONTROL {
        Some(2)
    } else if f.tp_status == ST_ISF {
        Some(3)
    } else if f.mass_error {
        Some(4)
    } else {
        None
    }
}

/// Mass defect added to the delta of a rule (Da) to make a decoy, times k = 1..=`DECOY_K`; a decoy match is a match by chance.
pub const DECOY_STEP: f64 = 0.0137;
pub const DECOY_K: u32 = 5;
/// A decoy must lie beyond this many ppm of every true delta, and a row matches a decoy within it.
pub const DECOY_PPM: f64 = 10.0;

/// The thresholds of the decoys (`tp.filter`): `Default` is the three constants above.
#[derive(Debug, Clone, PartialEq)]
pub struct DecoyParams {
    pub step: f64,
    pub k: u32,
    pub ppm: f64,
}

impl Default for DecoyParams {
    fn default() -> Self {
        DecoyParams {
            step: DECOY_STEP,
            k: DECOY_K,
            ppm: DECOY_PPM,
        }
    }
}

/// The decoy m/z: the ion m/z of each rule shifted by `DECOY_STEP` x k, dropping the ones within `DECOY_PPM` of any rule (a true match).
pub fn decoy_masses(rule_mz: &[f64]) -> Vec<f64> {
    decoy_masses_with(rule_mz, &DecoyParams::default())
}

/// `decoy_masses` with the thresholds of `p`.
pub fn decoy_masses_with(rule_mz: &[f64], p: &DecoyParams) -> Vec<f64> {
    let near = |a: f64, b: f64| (a - b).abs() / b.abs().max(1.0) * 1e6 <= p.ppm;
    let mut out: Vec<f64> = vec![];
    for &m in rule_mz {
        for k in 1..=p.k {
            let d = m + p.step * f64::from(k);
            if !rule_mz.iter().any(|&r| near(d, r)) && !out.iter().any(|&o| near(d, o)) {
                out.push(d);
            }
        }
    }
    out
}

/// `decoys` of the registry: how many decoys there are and how many of them are matched by a row that passes F1-F5. `rows` = (m/z, passes).
pub fn registry_decoys(
    rule_mz: &[f64],
    rows: impl IntoIterator<Item = (f64, bool)>,
) -> Option<(usize, usize)> {
    registry_decoys_with(rule_mz, rows, &DecoyParams::default())
}

/// `registry_decoys` with the thresholds of `p`.
pub fn registry_decoys_with(
    rule_mz: &[f64],
    rows: impl IntoIterator<Item = (f64, bool)>,
    p: &DecoyParams,
) -> Option<(usize, usize)> {
    let (masses, rows) = (
        decoy_masses_with(rule_mz, p),
        rows.into_iter().collect::<Vec<_>>(),
    );
    let hit = |d: f64| {
        rows.iter()
            .any(|&(mz, ok)| ok && (mz - d).abs() / d * 1e6 <= p.ppm)
    };
    (!masses.is_empty()).then(|| (masses.len(), masses.iter().filter(|&&d| hit(d)).count()))
}

/// `registry_decoys` over a table: the rows that are not the parent, with their `mz`, `status` and the facts the filters read.
pub fn table_decoys(
    hyps: &[Hyp],
    mz: &[f64],
    status: &[u8],
    facts: &[RowFacts],
) -> Option<(usize, usize)> {
    table_decoys_with(hyps, mz, status, facts, &DecoyParams::default())
}

/// `table_decoys` with the thresholds of `p`.
pub fn table_decoys_with(
    hyps: &[Hyp],
    mz: &[f64],
    status: &[u8],
    facts: &[RowFacts],
    p: &DecoyParams,
) -> Option<(usize, usize)> {
    let rule_mz: Vec<f64> = hyps.iter().map(|h| h.mz).collect();
    let rows = (0..mz.len()).filter(|&r| status[r] != ST_PARENT);
    registry_decoys_with(
        &rule_mz,
        rows.map(|r| (mz[r], first_hidden(&facts[r]).is_none())),
        p,
    )
}

/// Median of a slice (NaN when empty).
pub fn median(v: &[f64]) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    mzlab_core::signal::median_or_in(&mut s, f64::NAN)
}

/// The calibration of one file from the ppm errors of the parent and of its known fragments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileCal {
    pub median_ppm: f64,
    pub mad_ppm: f64,
    pub n: usize,
    /// max(3, 2 x MAD), never above 5 ppm.
    pub tolerance: f64,
}

pub fn calibrate(errors: &[f64]) -> FileCal {
    let med = median(errors);
    let mad = 1.4826 * median(&errors.iter().map(|e| (e - med).abs()).collect::<Vec<_>>());
    let tolerance = if mad.is_finite() {
        (2.0 * mad).clamp(TOL_MIN, TOL_MAX)
    } else {
        TOL_MIN
    };
    FileCal {
        median_ppm: if med.is_finite() { med } else { 0.0 },
        mad_ppm: if mad.is_finite() { mad } else { 0.0 },
        n: errors.len(),
        tolerance,
    }
}

/// Whether the error of a row (`ppm`, observed against the formula) is out of tolerance in the file of its best peak.
pub fn out_of_tolerance(ppm: f64, cal: &FileCal) -> bool {
    ppm.is_finite() && (ppm - cal.median_ppm).abs() > cal.tolerance
}

/// The registry: the ids (1-based) each filter hid, in the order of `STAGES`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Registry {
    pub hidden: [Vec<u32>; 5],
    /// Decoy masses passed through the filters (`decoys` of `filtri/1`): `(rules, survived)`, None until measured.
    pub decoys: Option<(usize, usize)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table from `features.align` alone has no product status: `row_facts` must not index it (the CLI aborted with exit 134 on it).
    #[test]
    fn a_table_without_product_status_has_every_row_in_the_view() {
        let mut t = crate::table::Aligned::with_capacity(2, 3);
        t.n_files = 2;
        t.mz = vec![300.0, 400.0, 500.0];
        t.rt = vec![5.0, 9.0, 7.0];
        assert!(t.tp.status.is_empty());
        let facts = row_facts(&t);
        assert_eq!(facts.len(), 3);
        assert!(facts.iter().all(|f| first_hidden(f).is_none()));
    }
}

/// Counterfactual assignment for review only. Never changes the filter registry,
/// the selected parent, the hypotheses or the product status.
#[derive(Debug, PartialEq)]
pub struct QualityTrace {
    pub id: u32,
    pub reasons: u8,
    pub member: Option<(f64, u8)>,
    pub formulas: Vec<String>,
    pub network_source: Option<(u32, String)>,
    pub unresolved: Option<&'static str>,
}

/// Replay the same candidate search for product rows hidden by F1. Keep rows
/// without a formula in the denominator and keep network evidence separate.
pub fn quality_traces(input: &super::Inputs<'_>) -> Vec<QualityTrace> {
    let table = input.table;
    let hypotheses: Vec<_> = input.hyps.iter().collect();
    let changes = super::change::Changes::of(input, &hypotheses);
    let mut traces = Vec::new();
    for (row, facts) in row_facts(table).iter().enumerate() {
        if !facts.bad_quality || facts.isotope || !matches!(facts.tp_status, ST_TP | ST_UNEXPLAINED)
        {
            continue;
        }
        let change = changes.row(input, &hypotheses, row);
        traces.push(trace(table, row, change));
    }
    crate::sortc::slice_by(&mut traces, |a, b| a.id.cmp(&b.id));
    traces
}

fn trace(table: &crate::table::Aligned, row: usize, change: super::change::Change) -> QualityTrace {
    QualityTrace {
        id: table.id(row),
        reasons: table.meta.qreason.get(row).copied().unwrap_or_default(),
        member: change.on,
        formulas: change
            .list
            .into_iter()
            .map(|candidate| candidate.neutral_formula)
            .collect(),
        network_source: change.from,
        unresolved: change.why,
    }
}

#[derive(Debug, PartialEq)]
pub struct QualityReview {
    pub trace: QualityTrace,
    /// Product or unexplained non-isotope before applying F1.
    pub eligible: bool,
    /// Independent annotation, even when the row is also eligible.
    pub negative: bool,
    /// None when the aligned table did not record quality flags.
    pub stored_flags: Option<u8>,
    /// None when no matched detections were supplied for this row.
    pub support: Option<Comparison>,
}

/// Replay the same candidate search for every eligible row and every annotated
/// negative, in table ID order. Both inputs use Aligned::id for this exact table,
/// not zero-based callback indices. Supply matched detections in the common
/// retention frame. Comparison flags describe those detections alone and never
/// replace the stored decision. Candidate hits on negatives remain review data.
pub fn quality_report(
    input: &super::Inputs<'_>,
    observations: &BTreeMap<u32, Vec<Observation>>,
    negatives: &BTreeSet<u32>,
    tolerance: f64,
) -> Vec<QualityReview> {
    let table = input.table;
    let hypotheses: Vec<_> = input.hyps.iter().collect();
    let changes = super::change::Changes::of(input, &hypotheses);
    let mut report = Vec::new();
    for (row, facts) in row_facts(table).iter().enumerate() {
        let id = table.id(row);
        let eligible = table.tp.status.get(row).is_some()
            && !facts.isotope
            && matches!(facts.tp_status, ST_TP | ST_UNEXPLAINED);
        let negative = negatives.contains(&id);
        if !eligible && !negative {
            continue;
        }
        let support = observations
            .get(&id)
            .filter(|cells| !cells.is_empty())
            .map(|cells| compare(cells, tolerance));
        report.push(QualityReview {
            trace: trace(table, row, changes.row(input, &hypotheses, row)),
            eligible,
            negative,
            stored_flags: table.meta.qreason.get(row).copied(),
            support,
        });
    }
    report
}

#[cfg(test)]
#[path = "quality_audit.rs"]
mod quality_audit;
