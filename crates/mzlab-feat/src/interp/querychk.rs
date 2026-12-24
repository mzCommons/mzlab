//! Checks of one library query: how pure the isolation of the precursor was and how well the MS1 isotope pattern fits each candidate formula.
//! Pure function over MS1 peaks already read around the precursor (no file access), so the CLI, the .wasm and the panel give the same bytes.
//! Purity uses the same rule as `ms2link` (the precursor and its isotope peaks); the isotope score is `mzlab_core::isoscore` and is only meaningful for high-resolution data.

use super::ms2link::{PURITY_MIN, PURITY_PPM};
use crate::axis::half;
use mzlab_core::composition::Counts;
use mzlab_core::formula_any::parse_formula_lenient;
use mzlab_core::isoscore::{isotope_score, IsoOpts};
use mzlab_core::rawms2_checks::is_own;

pub const SCHEMA: &str = "querychecks/1";
/// Tolerance of the isotope peaks, in ppm (high resolution).
pub const ISO_PPM: f64 = 5.0;

/// What the caller read from the file for one query.
pub struct Query<'a> {
    /// m/z of the precursor of the library entry.
    pub precursor: f64,
    /// Isolation window (low, high), when the MS2 gives one; otherwise a ±0.5 window around `precursor` is used.
    pub window: Option<(f64, f64)>,
    /// MS1 peaks (m/z, intensity) of the scan next to the MS2, inside a window wider than the isolation one.
    pub ms1: &'a [(f64, f64)],
    /// Ion formulas to test (the formula of the ion, not of the neutral molecule) with their charge.
    pub formulas: &'a [&'a str],
    pub charge: i32,
    /// High-resolution data: only then is the isotope score computed.
    pub hr: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Isotope {
    pub formula: String,
    /// `None` when the formula cannot be read, the pattern has no observed peak or the data is low resolution.
    pub score: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checks {
    /// Share of the intensity inside the isolation window that belongs to the precursor; `None` without MS1 peaks in it.
    pub purity: Option<f64>,
    pub chimeric: bool,
    pub isotopes: Vec<Isotope>,
}

pub fn run(q: &Query) -> Checks {
    let (lo, hi) = q.window.unwrap_or((q.precursor - 0.5, q.precursor + 0.5));
    let tol = half(q.precursor, PURITY_PPM);
    let z = q.charge.unsigned_abs().max(1);
    let (mut own, mut total) = (0.0, 0.0);
    for &(m, i) in q.ms1.iter().filter(|p| p.0 >= lo && p.0 <= hi) {
        total += i;
        if is_own(m - q.precursor, tol, z, q.hr) {
            own += i;
        }
    }
    let purity = (total > 0.0).then(|| own / total);
    let chimeric = purity.is_none_or(|p| p < PURITY_MIN);
    let isotopes = q.formulas.iter().map(|f| isotope(q, f)).collect();
    Checks {
        purity,
        chimeric,
        isotopes,
    }
}

fn isotope(q: &Query, f: &str) -> Isotope {
    let mut out = Isotope {
        formula: (*f).to_string(),
        score: None,
        error: None,
    };
    if !q.hr {
        return out;
    }
    let counts: Counts = parse_formula_lenient(f)
        .into_iter()
        .map(|(e, n)| (e, i64::try_from(n).unwrap_or(i64::MAX)))
        .collect();
    if counts.is_empty() {
        out.error = Some("formula".into());
        return out;
    }
    let o = IsoOpts {
        r200: 0.0,
        sigma_ppm: ISO_PPM,
        sigma_int: 0.1,
        min_rel: 1.0,
        noise_rel: 0.0,
        norm: "base",
    };
    match isotope_score(&counts, q.charge, q.ms1, &o) {
        Ok(s) => out.score = Some((s.score * 1e4).round() / 1e4),
        Err(e) => out.error = Some(e.to_string()),
    }
    out
}

#[cfg(test)]
#[path = "querychk_tests.rs"]
mod tests;
