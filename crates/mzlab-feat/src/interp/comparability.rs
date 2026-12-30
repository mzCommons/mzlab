//! Matched-acquisition comparability and retained/shifted/unobserved fragment evidence for parent-TP MS2 pairs (#8985).
//! Scoring is unchanged: this module only classifies acquisition strata, prevents equating eV with NCE, guards diagnostic absence on local detectability and precursor purity, supports charge-aware shifts and competing adduct explanations, and summarizes distinct comparable replicates by parent fragment identity.

use std::collections::BTreeSet;

#[path = "comparability_types.rs"]
mod types;
pub use types::*;
#[path = "comparability_iso.rs"]
mod iso;
pub use iso::{
    adduct_deltas, is_isotope_of_stronger, isotope_groups, ISOTOPE_SPACING, NEGATIVE_ADDUCT_DELTAS,
};

fn non_empty(s: &str) -> bool {
    !s.trim().is_empty()
}

fn norm(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

fn check_strata(
    a: &SpectrumMeta,
    b: &SpectrumMeta,
    p: &CompareParams,
) -> (Vec<Reason>, Vec<Reason>) {
    let (mut hard, mut unknown) = (Vec::new(), Vec::new());
    if a.missing_scan || b.missing_scan {
        hard.push(Reason::MissingScan);
    }
    if a.filtered || b.filtered {
        hard.push(Reason::FilteredSpectrum);
    }
    if !non_empty(&a.method) || !non_empty(&b.method) {
        unknown.push(Reason::MissingMethod);
    } else if norm(&a.method) != norm(&b.method) {
        hard.push(Reason::MethodMismatch);
    }
    if !non_empty(&a.instrument) || !non_empty(&b.instrument) {
        unknown.push(Reason::MissingInstrument);
    } else if norm(&a.instrument) != norm(&b.instrument) {
        hard.push(Reason::InstrumentMismatch);
    }
    match (a.energy_unit, b.energy_unit, a.energy_value, b.energy_value) {
        (EnergyUnit::Unknown, _, _, _)
        | (_, EnergyUnit::Unknown, _, _)
        | (_, _, None, _)
        | (_, _, _, None) => unknown.push(Reason::MissingEnergy),
        (_, _, Some(ea), Some(eb)) if !ea.is_finite() || !eb.is_finite() => {
            unknown.push(Reason::MissingEnergy);
        }
        (ua, ub, _, _) if ua != ub => hard.push(Reason::EnergyUnitMismatch),
        (_, _, Some(ea), Some(eb))
            if !p.energy_tol.is_finite() || (ea - eb).abs() > p.energy_tol =>
        {
            hard.push(Reason::EnergyMismatch);
        }
        _ => {}
    }
    let polarity = |m: &SpectrumMeta| m.polarity.filter(|v| matches!(v, -1 | 1));
    match (polarity(a), polarity(b)) {
        (None, _) | (_, None) => unknown.push(Reason::MissingPolarity),
        (Some(pa), Some(pb)) if pa != pb => hard.push(Reason::PolarityMismatch),
        _ => {}
    }
    let charge = |m: &SpectrumMeta| m.precursor_charge.filter(|v| *v > 0);
    match (charge(a), charge(b)) {
        (None, _) | (_, None) => unknown.push(Reason::MissingCharge),
        (Some(ca), Some(cb)) if ca != cb => hard.push(Reason::ChargeMismatch),
        _ => {}
    }
    // A malformed cutoff cannot establish either adequate isolation or a mixture.
    if !(0.0..=1.0).contains(&p.min_isolation_purity) {
        unknown.push(Reason::MissingIsolationPurity);
        return (hard, unknown);
    }
    for m in [a, b] {
        match m.isolation_purity {
            None => {
                if !unknown.contains(&Reason::MissingIsolationPurity) {
                    unknown.push(Reason::MissingIsolationPurity);
                }
            }
            Some(pur) if !pur.is_finite() || !(0.0..=1.0).contains(&pur) => {
                if !unknown.contains(&Reason::MissingIsolationPurity) {
                    unknown.push(Reason::MissingIsolationPurity);
                }
            }
            Some(pur) if pur < p.min_isolation_purity => {
                if !hard.contains(&Reason::MixedPrecursor) {
                    hard.push(Reason::MixedPrecursor);
                }
            }
            Some(_) => {}
        }
    }
    (hard, unknown)
}

/// Classify whether two MS2 scans were acquired under matched, comparable conditions.
pub fn assess_comparability(
    parent: &SpectrumMeta,
    tp: &SpectrumMeta,
    params: &CompareParams,
) -> Comparability {
    let (hard, unknown) = check_strata(parent, tp, params);
    if !hard.is_empty() {
        Comparability::Incomparable(hard)
    } else if !unknown.is_empty() {
        Comparability::Unassessable(unknown)
    } else {
        Comparability::Comparable
    }
}

fn match_peak(
    target: f64,
    charge: Option<u8>,
    peaks: &[FragPeak],
    tol_ppm: f64,
) -> (Option<(&FragPeak, f64)>, usize) {
    if !target.is_finite() || target <= 0.0 || !tol_ppm.is_finite() || tol_ppm < 0.0 {
        return (None, 0);
    }
    let tol = target * tol_ppm * 1e-6;
    let mut best: Option<(&FragPeak, f64)> = None;
    let mut hits = 0usize;
    for pk in peaks {
        if !pk.mz.is_finite() || pk.mz <= 0.0 {
            continue;
        }
        if let (Some(ca), Some(cb)) = (charge, pk.charge)
            && ca != cb
        {
            continue;
        }
        if (pk.mz - target).abs() <= tol {
            hits += 1;
            let ppm = (pk.mz - target) / target * 1e6;
            if best.is_none_or(|(_, b)| ppm.abs() < b.abs()) {
                best = Some((pk, ppm));
            }
        }
    }
    (best, hits)
}

fn shift_for_charge(delta_da: f64, charge: Option<u8>) -> Option<f64> {
    if !delta_da.is_finite() {
        return None;
    }
    let z = charge.unwrap_or(1);
    if z == 0 {
        return None;
    }
    Some(delta_da / f64::from(z))
}

fn competing_adduct_hits(
    parent_mz: f64,
    charge: Option<u8>,
    peaks: &[FragPeak],
    tol_ppm: f64,
    polarity: Option<i8>,
) -> usize {
    let mut hits = 0usize;
    for &delta in adduct_deltas(polarity) {
        if let Some(dmz) = shift_for_charge(delta, charge) {
            hits += match_peak(parent_mz + dmz, charge, peaks, tol_ppm).1;
            hits += match_peak(parent_mz - dmz, charge, peaks, tol_ppm).1;
        }
    }
    hits
}

fn absence_cause(
    parent_pk: &FragPeak,
    tp: &SpectrumMeta,
    comp: &Comparability,
    adduct_hits: usize,
    tol_ppm: f64,
) -> AbsenceCause {
    if tp.missing_scan {
        return AbsenceCause::MissingScan;
    }
    if tp.filtered {
        return AbsenceCause::FilteredSpectrum;
    }
    match comp {
        Comparability::Incomparable(r) if r.contains(&Reason::MixedPrecursor) => {
            return AbsenceCause::MixedPrecursor;
        }
        Comparability::Incomparable(r) if r.contains(&Reason::MissingScan) => {
            return AbsenceCause::MissingScan;
        }
        Comparability::Incomparable(r) if r.contains(&Reason::FilteredSpectrum) => {
            return AbsenceCause::FilteredSpectrum;
        }
        Comparability::Incomparable(_) => return AbsenceCause::IncomparableAcquisition,
        Comparability::Unassessable(_) => return AbsenceCause::UnassessableAcquisition,
        Comparability::Comparable => {}
    }
    // A search that could not run is not evidence of a missing fragment.
    if !tol_ppm.is_finite() || tol_ppm < 0.0 {
        return AbsenceCause::UnknownDetectability;
    }
    if adduct_hits > 0 {
        return AbsenceCause::CompetingExplanation;
    }
    let (Some(lo), Some(hi)) = (tp.mz_low, tp.mz_high) else {
        return AbsenceCause::UnknownDetectability;
    };
    if !lo.is_finite() || !hi.is_finite() || lo < 0.0 || lo >= hi {
        return AbsenceCause::UnknownDetectability;
    }
    if parent_pk.mz < lo {
        return AbsenceCause::LowMassCutoff;
    }
    if parent_pk.mz > hi {
        return AbsenceCause::OutOfWindow;
    }
    if !parent_pk.rel.is_finite() || parent_pk.rel < 0.0 {
        return AbsenceCause::UnknownDetectability;
    }
    match tp.min_rel_detectable {
        None => AbsenceCause::UnknownDetectability,
        Some(min_rel) if !min_rel.is_finite() || min_rel < 0.0 => {
            AbsenceCause::UnknownDetectability
        }
        Some(min_rel) if parent_pk.rel < min_rel => AbsenceCause::LowSignal,
        Some(_) => AbsenceCause::DiagnosticAbsent,
    }
}

fn count_outcomes(outcomes: &[FragmentOutcome]) -> EvidenceCounts {
    let mut c = EvidenceCounts::default();
    let (mut ret_g, mut sh_g, mut abs_g) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for (idx, o) in outcomes.iter().enumerate() {
        let gkey = |g: Option<u32>| g.map_or((false, idx as u32), |id| (true, id));
        match o {
            FragmentOutcome::Retained { corr_group, .. } => {
                c.retained_peaks += 1;
                ret_g.insert(gkey(*corr_group));
            }
            FragmentOutcome::Shifted { corr_group, .. } => {
                c.shifted_peaks += 1;
                sh_g.insert(gkey(*corr_group));
            }
            FragmentOutcome::Unobserved {
                cause: AbsenceCause::DiagnosticAbsent,
                corr_group,
                ..
            } => {
                c.diagnostic_absent_peaks += 1;
                abs_g.insert(gkey(*corr_group));
            }
            FragmentOutcome::Unobserved { .. } => {
                c.non_diagnostic_unobserved += 1;
            }
        }
    }
    c.retained_groups = ret_g.len();
    c.shifted_groups = sh_g.len();
    c.diagnostic_absent_groups = abs_g.len();
    c
}

/// Compare parent and TP spectra under matched acquisition conditions without modifying scores.
pub fn compare_pair(
    parent: &AcquiredSpectrum,
    tp: &AcquiredSpectrum,
    delta_da: f64,
    params: &CompareParams,
) -> PairReport {
    let comparability = assess_comparability(&parent.meta, &tp.meta, params);
    let mut outcomes = Vec::with_capacity(parent.peaks.len());
    for pk in &parent.peaks {
        if !pk.mz.is_finite() || pk.mz <= 0.0 {
            continue;
        }
        let (ret, ret_hits) = match_peak(pk.mz, pk.charge, &tp.peaks, params.tol_ppm);
        let dmz = shift_for_charge(delta_da, pk.charge);
        let (sh, sh_hits) = match dmz {
            Some(d) if d.abs() > 0.0 && pk.mz + d > 0.0 => {
                match_peak(pk.mz + d, pk.charge, &tp.peaks, params.tol_ppm)
            }
            _ => (None, 0),
        };
        let adduct_hits = competing_adduct_hits(
            pk.mz,
            pk.charge,
            &tp.peaks,
            params.tol_ppm,
            tp.meta.polarity,
        );
        // a matched product peak that may be the isotope of a stronger one is a second reading of the match
        let isotope_hit = usize::from(
            ret.or(sh)
                .is_some_and(|(m, _)| is_isotope_of_stronger(m, &tp.peaks, params.tol_ppm)),
        );
        let total_hits = ret_hits + sh_hits + adduct_hits + isotope_hit;
        let outcome = match (ret, sh) {
            (Some((m, ppm)), _) => FragmentOutcome::Retained {
                parent_mz: pk.mz,
                parent_charge: pk.charge,
                tp_mz: m.mz,
                ppm_err: ppm,
                competing: total_hits.saturating_sub(1),
                corr_group: pk.corr_group,
            },
            (None, Some((m, ppm))) => FragmentOutcome::Shifted {
                parent_mz: pk.mz,
                parent_charge: pk.charge,
                tp_mz: m.mz,
                ppm_err: ppm,
                delta_mz: dmz.unwrap_or(0.0),
                competing: total_hits.saturating_sub(1),
                corr_group: pk.corr_group,
            },
            (None, None) => FragmentOutcome::Unobserved {
                parent_mz: pk.mz,
                parent_charge: pk.charge,
                cause: absence_cause(pk, &tp.meta, &comparability, adduct_hits, params.tol_ppm),
                corr_group: pk.corr_group,
            },
        };
        outcomes.push(outcome);
    }
    let counts = count_outcomes(&outcomes);
    PairReport {
        parent_scan_id: parent.meta.scan_id.clone(),
        tp_scan_id: tp.meta.scan_id.clone(),
        comparability,
        outcomes,
        counts,
    }
}

fn same_parent_fragment(
    o: &FragmentOutcome,
    target_mz: f64,
    charge: Option<u8>,
    tol_ppm: f64,
) -> bool {
    if !target_mz.is_finite() || target_mz <= 0.0 || !tol_ppm.is_finite() || tol_ppm < 0.0 {
        return false;
    }
    if o.parent_charge() != charge {
        return false;
    }
    (o.parent_mz() - target_mz).abs() <= target_mz * tol_ppm * 1e-6
}

/// Summarize one parent fragment `(parent_mz, parent_charge)` across distinct comparable TP replicates.
/// Ignore incomparable acquisitions. Count each TP scan once per evidence type so
/// repeated reports cannot inflate support or hide contradictory observations.
/// Consistent diagnostic absence requires at least `params.min_replicates` (minimum 2) distinct comparable scans.
pub fn replicate_consensus(
    reports: &[PairReport],
    parent_mz: f64,
    parent_charge: Option<u8>,
    params: &CompareParams,
) -> ReplicateConsensus {
    let min_reps = params.min_replicates.max(2);
    let mut observed = BTreeSet::new();
    let mut absent = BTreeSet::new();
    for r in reports {
        let scan = r.tp_scan_id.trim();
        if r.comparability != Comparability::Comparable || scan.is_empty() {
            continue;
        }
        for outcome in r
            .outcomes
            .iter()
            .filter(|o| same_parent_fragment(o, parent_mz, parent_charge, params.tol_ppm))
        {
            match outcome {
                FragmentOutcome::Retained { .. } | FragmentOutcome::Shifted { .. } => {
                    observed.insert(scan);
                }
                FragmentOutcome::Unobserved {
                    cause: AbsenceCause::DiagnosticAbsent,
                    ..
                } => {
                    absent.insert(scan);
                }
                _ => {}
            }
        }
    }
    match (observed.len(), absent.len()) {
        (0, 0) => ReplicateConsensus::Unassessable,
        (o, 0) if o > 0 => ReplicateConsensus::ConsistentObserved,
        (0, a) if a >= min_reps => ReplicateConsensus::ConsistentDiagnosticAbsent,
        (0, _) => ReplicateConsensus::Unassessable,
        _ => ReplicateConsensus::Disagreement,
    }
}
