//! Matched-acquisition comparability and retained/shifted/unobserved fragment evidence for parent-TP MS2 pairs (#8985).
//! Scoring is unchanged: this module only classifies acquisition strata, prevents equating eV with NCE, guards diagnostic absence on local detectability and precursor purity, and tracks independent groups so correlated peaks are never double-counted.

use std::collections::BTreeSet;

/// Activation energy unit; `Ev` and `Nce` are never equated across spectra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyUnit {
    Ev,
    Nce,
    Unknown,
}

/// Acquisition metadata preserved for one traceable MS2 scan.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumMeta {
    pub scan_id: String,
    pub method: String,
    pub instrument: String,
    pub energy_unit: EnergyUnit,
    pub energy_value: Option<f64>,
    pub polarity: Option<i8>,
    pub precursor_mz: Option<f64>,
    pub precursor_charge: Option<u8>,
    /// Minimum isolation purity `[0, 1]` from precursor window check; `None` if unknown.
    pub isolation_purity: Option<f64>,
    /// Recorded MS2 scan m/z bounds (`mz_low` captures ion-trap low-mass cutoffs).
    pub mz_low: Option<f64>,
    pub mz_high: Option<f64>,
    /// Minimum relative intensity (%) reliably detectable in this scan; `None` if unknown.
    pub min_rel_detectable: Option<f64>,
    pub filtered: bool,
    pub missing_scan: bool,
}

/// One MS2 peak with optional charge and correlation/isotope group to prevent double-counting.
#[derive(Debug, Clone, PartialEq)]
pub struct FragPeak {
    pub mz: f64,
    /// Relative intensity (%) of the base peak.
    pub rel: f64,
    pub charge: Option<u8>,
    /// Shared group ID for isotopes or tightly correlated fragments; `None` means singleton.
    pub corr_group: Option<u32>,
}

/// A traceable MS2 spectrum paired with its acquisition metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct AcquiredSpectrum {
    pub meta: SpectrumMeta,
    pub peaks: Vec<FragPeak>,
}

/// Thresholds controlling acquisition comparability and fragment matching.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompareParams {
    pub tol_ppm: f64,
    pub energy_tol: f64,
    pub min_isolation_purity: f64,
}

impl Default for CompareParams {
    fn default() -> Self {
        Self {
            tol_ppm: 10.0,
            energy_tol: 5.0,
            min_isolation_purity: 0.7,
        }
    }
}

/// Specific reason two spectra cannot be directly compared or cannot be assessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    MissingScan,
    MissingMethod,
    MissingInstrument,
    MissingEnergy,
    MissingPolarity,
    MissingCharge,
    MissingScanRange,
    UnknownDetectability,
    MethodMismatch,
    InstrumentMismatch,
    EnergyUnitMismatch,
    EnergyMismatch,
    PolarityMismatch,
    ChargeMismatch,
    MixedPrecursor,
    FilteredSpectrum,
}

/// Overall comparability of a parent/TP MS2 acquisition pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comparability {
    Comparable,
    Incomparable(Vec<Reason>),
    Unassessable(Vec<Reason>),
}

/// Cause explaining why a parent fragment was not observed in the TP spectrum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsenceCause {
    MissingScan,
    FilteredSpectrum,
    MixedPrecursor,
    IncomparableAcquisition,
    UnassessableAcquisition,
    LowMassCutoff,
    OutOfWindow,
    LowSignal,
    UnknownDetectability,
    /// Reproducibly diagnosable absence under matched, clean, in-window conditions.
    DiagnosticAbsent,
}

/// Classification of one parent fragment against a TP spectrum.
#[derive(Debug, Clone, PartialEq)]
pub enum FragmentOutcome {
    Retained {
        parent_mz: f64,
        tp_mz: f64,
        ppm_err: f64,
        competing: usize,
        corr_group: Option<u32>,
    },
    Shifted {
        parent_mz: f64,
        tp_mz: f64,
        ppm_err: f64,
        delta_mz: f64,
        competing: usize,
        corr_group: Option<u32>,
    },
    Unobserved {
        parent_mz: f64,
        cause: AbsenceCause,
        corr_group: Option<u32>,
    },
}

/// Independent (de-duplicated by `corr_group`) counts across a single comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvidenceCounts {
    pub retained_peaks: usize,
    pub retained_groups: usize,
    pub shifted_peaks: usize,
    pub shifted_groups: usize,
    pub diagnostic_absent_peaks: usize,
    pub diagnostic_absent_groups: usize,
    pub non_diagnostic_unobserved: usize,
}

/// Result of comparing one parent spectrum and one TP spectrum with traceable scan IDs preserved.
#[derive(Debug, Clone, PartialEq)]
pub struct PairReport {
    pub parent_scan_id: String,
    pub tp_scan_id: String,
    pub comparability: Comparability,
    pub outcomes: Vec<FragmentOutcome>,
    pub counts: EvidenceCounts,
}

/// Replicate consensus for one parent fragment across paired comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicateConsensus {
    ConsistentObserved,
    ConsistentDiagnosticAbsent,
    Disagreement,
    Unassessable,
}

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
        | (_, _, _, None) => {
            unknown.push(Reason::MissingEnergy);
        }
        (ua, ub, _, _) if ua != ub => hard.push(Reason::EnergyUnitMismatch),
        (_, _, Some(ea), Some(eb)) if (ea - eb).abs() > p.energy_tol => {
            hard.push(Reason::EnergyMismatch)
        }
        _ => {}
    }
    match (a.polarity, b.polarity) {
        (None, _) | (_, None) => unknown.push(Reason::MissingPolarity),
        (Some(pa), Some(pb)) if pa != pb => hard.push(Reason::PolarityMismatch),
        _ => {}
    }
    match (a.precursor_charge, b.precursor_charge) {
        (None, _) | (_, None) => unknown.push(Reason::MissingCharge),
        (Some(ca), Some(cb)) if ca != cb => hard.push(Reason::ChargeMismatch),
        _ => {}
    }
    for m in [a, b] {
        if m.isolation_purity
            .is_some_and(|pur| pur < p.min_isolation_purity)
        {
            hard.push(Reason::MixedPrecursor);
            break;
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

fn match_peak<'a>(
    target: f64,
    charge: Option<u8>,
    peaks: &'a [FragPeak],
    tol_ppm: f64,
) -> (Option<(&'a FragPeak, f64)>, usize) {
    let tol = target.abs() * tol_ppm * 1e-6;
    let mut best: Option<(&FragPeak, f64)> = None;
    let mut hits = 0usize;
    for pk in peaks {
        if let (Some(ca), Some(cb)) = (charge, pk.charge)
            && ca != cb
        {
            continue;
        }
        let diff = (pk.mz - target).abs();
        if diff <= tol {
            hits += 1;
            let ppm = (pk.mz - target) / target * 1e6;
            if best.is_none_or(|(_, b)| ppm.abs() < b.abs()) {
                best = Some((pk, ppm));
            }
        }
    }
    (best, hits)
}

fn absence_cause(parent_pk: &FragPeak, tp: &SpectrumMeta, comp: &Comparability) -> AbsenceCause {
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
    let (Some(lo), Some(hi)) = (tp.mz_low, tp.mz_high) else {
        return AbsenceCause::UnknownDetectability;
    };
    if parent_pk.mz < lo {
        return AbsenceCause::LowMassCutoff;
    }
    if parent_pk.mz > hi {
        return AbsenceCause::OutOfWindow;
    }
    match tp.min_rel_detectable {
        None => AbsenceCause::UnknownDetectability,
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
    delta_mz: f64,
    params: &CompareParams,
) -> PairReport {
    let comparability = assess_comparability(&parent.meta, &tp.meta, params);
    let mut outcomes = Vec::with_capacity(parent.peaks.len());
    for pk in &parent.peaks {
        if !pk.mz.is_finite() || pk.mz <= 0.0 {
            continue;
        }
        let (ret, ret_hits) = match_peak(pk.mz, pk.charge, &tp.peaks, params.tol_ppm);
        let shift_target = pk.mz + delta_mz;
        let (sh, sh_hits) = if delta_mz.abs() > 0.0 && shift_target > 0.0 {
            match_peak(shift_target, pk.charge, &tp.peaks, params.tol_ppm)
        } else {
            (None, 0)
        };
        let total_hits = ret_hits + sh_hits;
        let outcome = match (ret, sh) {
            (Some((m, ppm)), _) => FragmentOutcome::Retained {
                parent_mz: pk.mz,
                tp_mz: m.mz,
                ppm_err: ppm,
                competing: total_hits.saturating_sub(1),
                corr_group: pk.corr_group,
            },
            (None, Some((m, ppm))) => FragmentOutcome::Shifted {
                parent_mz: pk.mz,
                tp_mz: m.mz,
                ppm_err: ppm,
                delta_mz,
                competing: total_hits.saturating_sub(1),
                corr_group: pk.corr_group,
            },
            (None, None) => FragmentOutcome::Unobserved {
                parent_mz: pk.mz,
                cause: absence_cause(pk, &tp.meta, &comparability),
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

/// Summarize one parent fragment index across replicate pair reports.
pub fn replicate_consensus(reports: &[PairReport], fragment_idx: usize) -> ReplicateConsensus {
    let (mut obs, mut diag_abs) = (0usize, 0usize);
    for r in reports {
        match r.outcomes.get(fragment_idx) {
            Some(FragmentOutcome::Retained { .. } | FragmentOutcome::Shifted { .. }) => obs += 1,
            Some(FragmentOutcome::Unobserved {
                cause: AbsenceCause::DiagnosticAbsent,
                ..
            }) => diag_abs += 1,
            _ => {}
        }
    }
    match (obs, diag_abs) {
        (0, 0) => ReplicateConsensus::Unassessable,
        (o, 0) if o > 0 => ReplicateConsensus::ConsistentObserved,
        (0, a) if a > 0 => ReplicateConsensus::ConsistentDiagnosticAbsent,
        _ => ReplicateConsensus::Disagreement,
    }
}
