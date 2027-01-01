//! The temperature correction of a time of flight: the flight tube grows with the temperature, so a scan acquired warmer than the calibration reads its m/z high. A scan asks for the correction with
//! `Use temp correction` in `_FUNCnnn.STS`, which gives its temperature and the coefficient (ppm per degree); `Cal Temperature` of `_HEADER.TXT` is the temperature of the calibration.

use super::inf::WatersHeader;
use super::load::Fun;
use super::lockmass::State;
use super::reader::WatersReader;
use crate::lockratio::ppm;
use mzlab_core::readers::Field;

/// A temperature further than this from the one of the calibration (degrees), or a coefficient past this (ppm per degree), is a damaged value.
const AWAY_MAX: f64 = 100.0;
const COEF_MAX: f64 = 500.0;

/// The temperature of the calibration, when the header gives one.
pub(super) fn calibrated_at(header: &WatersHeader) -> Option<f64> {
    let t = header.get("Cal Temperature")?.parse::<f64>().ok()?;
    t.is_finite().then_some(t)
}

/// What the m/z of scan `k` of `f` are multiplied by. `Ok(None)`: it asks for no correction (or is stored already calibrated); `Err`: it asks, and what
/// the correction needs is not there.
pub(super) fn factor(f: &Fun, k: usize, cal: Option<f64>) -> Result<Option<f64>, ()> {
    // a function of channels (MRM, SIR) or of the diode array has no time of flight
    let Some(t) = f.sts.as_ref().filter(|t| t.warm && f.cod.is_some()) else {
        return Ok(None);
    };
    if f.righe.get(k).is_none_or(|r| r.calibrated()) {
        return Ok(None);
    }
    // a record that is not there, or was never written, does not say the scan asks for nothing
    if t.blank(k) {
        return Err(());
    }
    if t.value("Use temp correction", k) == Some(0.0) {
        return Ok(None);
    }
    let away = t
        .value("Temperature correction", k)
        .zip(cal)
        .map(|(a, c)| a - c);
    let coef = t.value("Temperature coefficient", k);
    match (away, coef) {
        (Some(d), Some(c)) if d.abs() <= AWAY_MAX && (0.0..=COEF_MAX).contains(&c) => {
            Ok(Some(1.0 / (1.0 + d * c * 1e-6)))
        }
        _ => Err(()),
    }
}

/// The notices of the scans of `f` that ask for the correction and cannot have it.
pub(super) fn note(f: &Fun, cal: Option<f64>) -> Option<String> {
    let lost = (0..f.righe.len())
        .filter(|&k| f.righe[k].count > 0 && factor(f, k, cal).is_err())
        .count();
    let n = f.f.indice;
    let why = if cal.is_none() {
        "no calibration temperature in _HEADER.TXT"
    } else {
        "no usable temperature in the .STS"
    };
    (lost > 0).then(|| {
        format!("function {n}: temperature correction asked in _FUNC{n:03}.STS, not applied to {lost} scans ({why}): their m/z can be off by tens of ppm")
    })
}

/// What the header of scan `k` says of the correction, when it is made.
pub(super) fn said(f: &Fun, k: usize, cal: Option<f64>) -> Option<Field> {
    let x = factor(f, k, cal).ok().flatten()?;
    Some(Field {
        name: "temperature correction (ppm)".into(),
        valore: ppm(x).to_string(),
        unita: None,
        cv: None,
    })
}

impl WatersReader {
    /// What the m/z of scan `r` of function `i`, calibrated, are multiplied by: the lock mass, else the temperature correction the scan asks for.
    /// Never both: the lock mass is measured on the flight tube as it was, so it takes the expansion out by itself.
    pub(super) fn scale(&self, i: usize, r: usize, rt: f64) -> Option<f64> {
        let f = &self.funs[i];
        let lock = self.ratio(rt).filter(|_| f.righe[r].measured_profile());
        let cal = calibrated_at(&self.testata);
        lock.or_else(|| factor(f, r, cal).ok().flatten())
    }

    /// Whether a scan of the folder is corrected for the temperature of the flight tube: one that asks without what the correction needs is not.
    pub(super) fn warmed(&self) -> bool {
        let locked = matches!(self.lock, State::Applies(_)) && !self.uncorrected;
        let cal = calibrated_at(&self.testata);
        self.funs.iter().any(|f| {
            f.righe.iter().enumerate().any(|(k, r)| {
                let lock = locked && r.measured_profile();
                r.count > 0 && !lock && factor(f, k, cal).is_ok_and(|x| x.is_some())
            })
        })
    }
}
