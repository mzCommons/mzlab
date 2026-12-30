//! Alternative F1 evidence for review. The stored row flags and filters stay unchanged.

use super::{summarize, Window, WINDOW_PPM};
use crate::quality::REASON_NOTES;
use crate::table::{Aligned, FileFeatures};
use mzlab_core::error::Result;

/// Observe exactly the detected peaks used to build row metadata. The callback
/// receives the row, file, loaded features and local feature index. It can copy
/// the original scores and reason bits without retaining the whole series.
pub fn compute(
    table: &mut Aligned,
    load: &mut dyn FnMut(usize, (f64, f64)) -> Result<FileFeatures>,
    matched: impl FnMut(usize, usize, &FileFeatures, usize),
) -> Result<()> {
    summarize(
        table,
        Window {
            tol: WINDOW_PPM,
            da: 0.0,
        },
        load,
        matched,
    )
}

/// One matched detection. Times are relative to the same experiment.
/// Controls have no treatment time. Retention must be in the common frame.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub file: usize,
    pub experiment: usize,
    pub minutes: Option<f64>,
    pub retention: f64,
    pub reasons: u8,
}

/// A distinct diagnostic on a matched detection, including controls and broad peaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Warning {
    pub experiment: usize,
    pub file: usize,
    pub reasons: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    /// Sorted by experiment, file and original mask. Repeated identical observations
    /// do not create extra warnings or combine unrelated reasons.
    pub warnings: Vec<Warning>,
    pub original_flags: u8,
    pub aggregate_fails: bool,
    pub supported_files: Vec<usize>,
    pub distinct_times: bool,
}

/// Compare the existing OR with any supported treated file and two
/// consistent treatment times. A lone detection remains available for review.
pub fn compare(cells: &[Observation], tolerance: f64) -> Comparison {
    let mut warnings = Vec::new();
    let mut supported = Vec::new();
    for c in cells {
        if c.reasons != 0 {
            warnings.push(Warning {
                experiment: c.experiment,
                file: c.file,
                reasons: c.reasons,
            });
        }
        if c.reasons & !REASON_NOTES != 0 || !c.retention.is_finite() {
            continue;
        }
        if let Some(time) = c.minutes.filter(|t| t.is_finite() && *t > 0.0) {
            supported.push((c, time));
        }
    }
    let distinct_times = tolerance.is_finite()
        && supported.iter().enumerate().any(|(i, (a, t))| {
            supported[i + 1..].iter().any(|(b, u)| {
                a.experiment == b.experiment
                    && a.file != b.file
                    && t != u
                    && (a.retention - b.retention).abs() <= tolerance
            })
        });
    let mut supported_files: Vec<_> = supported.iter().map(|(c, _)| c.file).collect();
    crate::sortc::ord(&mut supported_files);
    supported_files.dedup();
    crate::sortc::ord(&mut warnings);
    warnings.dedup();
    let flags = warnings.iter().fold(0, |a, warning| a | warning.reasons);
    Comparison {
        warnings,
        original_flags: flags,
        aggregate_fails: flags & !REASON_NOTES != 0,
        supported_files,
        distinct_times,
    }
}

/// Evidence for one stored reason. A note or an unknown bit need not have
/// a numerical threshold. Missing measurements are distinct from zero.
#[derive(Debug, PartialEq)]
pub struct ReasonDetail {
    pub row: usize,
    pub file: usize,
    pub feature: usize,
    pub reason: u8,
    pub value: Option<f64>,
    pub minimum: Option<f64>,
}

/// Use inside the matched callback with the original detection recipe.
/// Stored flags are authoritative: rounded scores may equal the limit.
/// An absent mask is not equivalent to a detection with no warnings.
pub fn explain(
    row: usize,
    file: usize,
    features: &FileFeatures,
    feature: usize,
    recipe: &crate::quality::QParams,
) -> Option<Vec<ReasonDetail>> {
    use crate::quality::{Q_POINTS, Q_SHAPE, Q_SNR};
    let mut mask = *features.qreason.get(feature)?;
    let mut details = Vec::new();
    while mask != 0 {
        let reason = 1u8 << mask.trailing_zeros();
        mask &= !reason;
        let (value, minimum) = match reason {
            Q_SHAPE => (
                features.shape.get(feature).copied().map(f64::from),
                Some(recipe.min_shape),
            ),
            Q_SNR => (
                features.snr.get(feature).copied().map(f64::from),
                Some(recipe.min_snr),
            ),
            Q_POINTS => (
                features.npts.get(feature).copied().map(f64::from),
                Some(f64::from(recipe.min_points)),
            ),
            _ => (None, None),
        };
        details.push(ReasonDetail {
            row,
            file,
            feature,
            reason,
            value: value.filter(|v| v.is_finite()),
            minimum: minimum.filter(|v| v.is_finite()),
        });
    }
    Some(details)
}

#[cfg(test)]
#[path = "f1_audit_tests.rs"]
mod tests;
