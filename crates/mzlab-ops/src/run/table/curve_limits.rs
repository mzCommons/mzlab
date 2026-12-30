//! The calibrated range and the LOD/LOQ of one analyte of `quant.curve@1`, what the log says of the peaks and the warnings of a run (split from
//! `curve.rs` for its size).

use super::*;

impl Run<'_> {
    /// The peaks that give no number, or give one with a doubt.
    pub(super) fn note_peaks(&mut self) {
        for r in self.resp {
            if r.several > 0 {
                let n = r.several.to_string();
                self.note(
                    &r.analyte,
                    &r.sample,
                    "treated_as_no_response",
                    "several_peaks",
                    &n,
                );
            }
            match r.peak.as_deref() {
                Some("edge") => {
                    self.note(&r.analyte, &r.sample, "kept", "peak_at_window_edge", "edge")
                }
                Some(p) => self.note(
                    &r.analyte,
                    &r.sample,
                    if r.signal.is_some() {
                        "kept" // a state the user accepts
                    } else {
                        "treated_as_no_response"
                    },
                    "peak_status",
                    p,
                ),
                None => {}
            }
            if let Some(v) = r.bad_snr {
                self.note(
                    &r.analyte,
                    &r.sample,
                    "snr_not_used",
                    "snr_not_positive",
                    &format!("{v}"),
                );
            }
        }
    }

    /// An internal standard is not fitted; the peaks of it the user left out are logged too (the analytes then get no ratio there).
    pub(super) fn log_is(&mut self, a: &str) {
        self.note(a, "", "not_fitted", "internal_standard", "");
        for (s, why) in self.set.exclusions_of(a) {
            self.note(a, &s, "excluded", "excluded_by_user", &why);
        }
    }

    /// The calibrated range: from the lowest standard above zero (the LLOQ; a zero standard helps the fit but quantifies nothing) to the highest.
    pub(super) fn range(&mut self, a: &str, xs: &[f64], fitted: bool) -> (f64, f64) {
        let min = |v: &mut dyn Iterator<Item = f64>| v.fold(f64::INFINITY, f64::min);
        let lo = min(&mut xs.iter().copied().filter(|x| *x > 0.0));
        let all = min(&mut xs.iter().copied());
        let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !lo.is_finite() {
            return (all, hi);
        }
        if fitted && all < lo {
            let note = format!("{lo}");
            self.note(a, "", "range_lower", "lowest_nonzero_standard", &note);
        }
        (lo, hi)
    }

    /// LOD and LOQ by both conventions; an ICH value that cannot be computed says why in the log.
    pub(super) fn limits(&mut self, o: &mut Out, a: &str, f: Option<&Fit>, sn_pts: &[(f64, f64)]) {
        let slope = f.map(|f| f.b).filter(|b| *b > 0.0);
        if let Some(f) = f {
            if f.s_yx.is_none() {
                self.note(a, "", "limit_not_computed", "no_degrees_of_freedom", "ich");
            }
            if slope.is_none() {
                let note = format!("{}", f.b);
                self.note(a, "", "limit_not_computed", "slope_not_positive", &note);
            }
        }
        let ich = |k: f64| f.and_then(|f| f.s_yx).zip(slope).map(|(s, b)| k * s / b);
        let sn = |k: f64| f.and(sn_limit(sn_pts, k));
        limits(o, "lod", ich(LOD_K), sn(LOD_SN), ["3.3", "3"]);
        limits(o, "loq", ich(LOQ_K), sn(LOQ_SN), ["10", "10"]);
    }
}

/// The `warn.flow.curve.*` keys of the conditions met.
pub(super) fn warnings(run: &Run<'_>) -> Vec<String> {
    let excluded = run.log.iter().any(|l| l.choice == "excluded");
    let unlisted = run.log.iter().any(|l| l.reason == "not_in_standards");
    let reason = |r: &str| run.log.iter().any(|l| l.reason == r);
    let not_positive = reason("response_not_positive");
    let (edge, unit) = (reason("peak_at_window_edge"), reason("unit_differs"));
    let keys = [
        "warn.flow.curve.failed",
        "warn.flow.curve.excluded",
        "warn.flow.curve.range",
        "warn.flow.curve.noResponse",
        "warn.flow.curve.unlisted",
        "warn.flow.curve.missingConcentration",
        "warn.flow.curve.notPositive",
        "warn.flow.curve.edge",
        "warn.flow.curve.unit",
        "warn.flow.curve.ambiguous",
        "warn.flow.curve.unmatched",
        "warn.flow.curve.several",
        "warn.flow.curve.batches",
        "warn.flow.curve.highest",
        "warn.flow.curve.blank",
        "warn.flow.curve.ionRatio",
    ];
    let on = [
        run.warn[0],
        excluded,
        run.warn[1],
        run.warn[2],
        unlisted,
        reason("missing_concentration"),
        not_positive,
        edge,
        unit,
        reason("ambiguous_root"),
        reason("unmatched_peak"),
        reason("several_peaks"),
        reason("batches_together"),
        reason("highest_standard_low"),
        reason("blank_high"),
        reason("ion_ratio_failed"),
    ];
    keys.iter()
        .zip(on)
        .filter(|(_, on)| *on)
        .map(|(k, _)| k.to_string())
        .collect()
}
