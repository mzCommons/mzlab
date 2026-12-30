//! Types for matched-acquisition parent/TP MS2 comparability and fragment outcome classification (#8985).

/// Common adduct-swap mass differences (Da) checked as competing explanations (Na/H, K/H, NH4/H).
pub const COMPETING_ADDUCT_DELTAS: [f64; 3] = [21.981_943, 37.955_882, 17.026_549];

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
    /// Minimum number of distinct comparable TP scans required to call consistent diagnostic absence.
    pub min_replicates: usize,
}

impl Default for CompareParams {
    fn default() -> Self {
        Self {
            tol_ppm: 10.0,
            energy_tol: 5.0,
            min_isolation_purity: 0.7,
            min_replicates: 2,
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
    MissingIsolationPurity,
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
    /// A competing adduct/isotope ion sits at an alternative shifted m/z; absence is ambiguous.
    CompetingExplanation,
    /// Reproducibly diagnosable absence under matched, clean, in-window conditions.
    DiagnosticAbsent,
}

/// Classification of one parent fragment against a TP spectrum.
#[derive(Debug, Clone, PartialEq)]
pub enum FragmentOutcome {
    Retained {
        parent_mz: f64,
        parent_charge: Option<u8>,
        tp_mz: f64,
        ppm_err: f64,
        competing: usize,
        corr_group: Option<u32>,
    },
    Shifted {
        parent_mz: f64,
        parent_charge: Option<u8>,
        tp_mz: f64,
        ppm_err: f64,
        delta_mz: f64,
        competing: usize,
        corr_group: Option<u32>,
    },
    Unobserved {
        parent_mz: f64,
        parent_charge: Option<u8>,
        cause: AbsenceCause,
        corr_group: Option<u32>,
    },
}

impl FragmentOutcome {
    pub fn parent_mz(&self) -> f64 {
        match self {
            Self::Retained { parent_mz, .. }
            | Self::Shifted { parent_mz, .. }
            | Self::Unobserved { parent_mz, .. } => *parent_mz,
        }
    }

    pub fn corr_group(&self) -> Option<u32> {
        match self {
            Self::Retained { corr_group, .. }
            | Self::Shifted { corr_group, .. }
            | Self::Unobserved { corr_group, .. } => *corr_group,
        }
    }

    pub fn parent_charge(&self) -> Option<u8> {
        match self {
            Self::Retained { parent_charge, .. }
            | Self::Shifted { parent_charge, .. }
            | Self::Unobserved { parent_charge, .. } => *parent_charge,
        }
    }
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

/// Replicate consensus for one parent fragment across distinct comparable paired comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicateConsensus {
    ConsistentObserved,
    ConsistentDiagnosticAbsent,
    Disagreement,
    Unassessable,
}
