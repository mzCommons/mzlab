//! ANDI-Chromatography (ASTM E1947, netCDF-3): one detector trace (FID, UV…) as an analog chromatogram. The points are `ordinate_values`; their times are `raw_data_retention` (seconds) or,
//! for a uniform sampling, `actual_delay_time + i * actual_sampling_interval`. A fill value is no value; a time is never made up.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::readers::{ChromatogramEntry, Limits};

use super::ms::counts::{column, is_fill};
use super::netcdf::{scale, Cdf};

/// A text the file keeps as a global attribute or as a `char` variable.
fn text(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits, name: &str) -> Option<String> {
    cdf.text(name).map(str::to_string).or_else(|| {
        let v = cdf.find(name)?;
        cdf.strings(data, limits, v)
            .ok()?
            .into_iter()
            .find(|s| !s.is_empty())
    })
}

/// A scalar variable (or global attribute) as a number; a fill value is none.
fn scalar(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits, name: &str) -> Option<f64> {
    let x = cdf.number(name).or_else(|| {
        let v = cdf.find(name)?;
        let mut x = cdf.read(data, limits, v, 0, cdf.elements(v).min(1)).ok()?;
        x.retain(|&y| !is_fill(v, y));
        scale(&mut x, v);
        x.first().copied()
    });
    x.filter(|x| x.is_finite() && *x != -9999.0)
}

/// Where the times of the points come from.
enum Times {
    /// `raw_data_retention`, one per point (NaN: that point has none).
    Each(Vec<f64>),
    /// Delay and sampling interval.
    Even(f64, f64),
}

/// The time base of the `n` points. A `raw_data_retention` that was never written (all fill values) is no time base.
fn times(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits, n: u64) -> Result<Times> {
    if cdf
        .find("raw_data_retention")
        .is_some_and(|r| cdf.elements(r) == n)
    {
        let t = column(cdf, data, limits, "raw_data_retention")?.unwrap_or_default();
        if t.iter().any(|x| x.is_finite()) {
            return Ok(Times::Each(t));
        }
    }
    let delay = scalar(cdf, data, limits, "actual_delay_time").unwrap_or(0.0);
    match scalar(cdf, data, limits, "actual_sampling_interval").filter(|p| *p > 0.0) {
        Some(p) => Ok(Times::Even(delay, p)),
        None if n < 2 => Ok(Times::Even(delay, 0.0)),
        None => Err(Error::new("err.file.cdfNoTimes")),
    }
}

/// A file whose trace has no time base does not open.
pub(super) fn check(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits) -> Result<()> {
    let Some(v) = cdf.find("ordinate_values") else {
        return Ok(());
    };
    let n = cdf.count(v, limits)? as u64;
    times(cdf, data, limits, n).map(drop)
}

fn id(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits) -> String {
    text(cdf, data, limits, "detector_name").unwrap_or_else(|| "Detector".into())
}

fn units(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits) -> String {
    let da_var = cdf
        .find("ordinate_values")
        .and_then(|v| v.text("units"))
        .map(str::to_string);
    da_var
        .filter(|u| !u.is_empty())
        .or_else(|| text(cdf, data, limits, "detector_unit"))
        .or_else(|| text(cdf, data, limits, "detector_units"))
        .unwrap_or_default()
}

/// The one chromatogram of the file.
pub(super) fn entries(cdf: &Cdf, data: &mut dyn ReadAt, limits: &Limits) -> Vec<ChromatogramEntry> {
    vec![ChromatogramEntry {
        id: id(cdf, data, limits),
        tipo: ChromKind::Analog,
        unita: units(cdf, data, limits),
        terms: Default::default(),
    }]
}

/// The trace `name`: times in minutes, the ordinates scaled by `scale_factor`/`add_offset` when the variable has them. A point whose time or
/// value is a fill is no point.
pub(super) fn trace(
    cdf: &Cdf,
    data: &mut dyn ReadAt,
    limits: &Limits,
    name: &str,
) -> Result<Chromatogram> {
    let id = id(cdf, data, limits);
    let v = cdf
        .find("ordinate_values")
        .filter(|_| name == id)
        .ok_or_else(|| Error::new("err.channel.unknown").with("id", name))?;
    let n = cdf.count(v, limits)? as u64;
    let y = column(cdf, data, limits, "ordinate_values")?.unwrap_or_default();
    let base = times(cdf, data, limits, n)?;
    // `retention_unit` names the unit of every retention value of the file ("Minutes", "time in minutes"); the standard says seconds when it is missing
    let minutes = ["retention_unit", "retention_units"]
        .iter()
        .find_map(|a| cdf.text(a))
        .is_some_and(|u| u.to_ascii_lowercase().contains("min"));
    let per_minute = if minutes { 1.0 } else { 60.0 };
    let (time, intensity): (Vec<f64>, Vec<f64>) = y
        .into_iter()
        .enumerate()
        .filter_map(|(i, y)| {
            let t = match &base {
                Times::Each(t) => t[i],
                Times::Even(d, p) => d + i as f64 * p,
            };
            (t.is_finite() && !y.is_nan()).then_some((t / per_minute, y))
        })
        .unzip();
    Ok(Chromatogram {
        index: 0,
        id,
        kind: ChromKind::Analog,
        q1: None,
        q3: None,
        unit: units(cdf, data, limits),
        time,
        intensity,
    })
}
