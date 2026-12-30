//! From raw areas to the matrix scavenging: each run of a table of times and areas gives an initial rate with its
//! standard error, the rates of a matrix give the saturation fit, and blank and sample give the contrast.

use super::super::{earliest, psum};
use super::contrast::{compare, Contrast, Maximum};
use super::curve::{fit, Fit, Run};
use super::initial_rate;
use crate::error::{Error, Result};
use crate::samples::{csv_detect, csv_records};

/// The two matrices a table may name, in the order of the results.
pub const MATRICES: [&str; 2] = ["blank", "sample"];

/// The points of one run: a prepared probe concentration and the areas measured over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub id: String,
    /// Index into `MATRICES`.
    pub matrix: usize,
    pub concentration: f64,
    pub times: Vec<f64>,
    pub areas: Vec<f64>,
}

/// The initial rate of one run. `se` is the asymptotic standard error of the decay fit times the concentration.
#[derive(Debug)]
pub struct RunRate {
    pub id: String,
    pub matrix: usize,
    pub concentration: f64,
    pub rate: f64,
    pub se: f64,
    pub interval: [f64; 2],
}

#[derive(Debug)]
pub struct Chain<'a> {
    pub runs: Vec<RunRate>,
    /// Runs with no usable decay (fewer than five points, no fall, or a fall too fast to resolve).
    pub skipped: Vec<String>,
    pub fits: [Option<Fit>; 2],
    pub contrast: Option<Contrast<'a>>,
}

/// Reads `run`, `matrix` (blank or sample), `concentration`, `time`, `area`; one row per point, the runs in the order they first appear.
pub fn read(text: &str) -> Result<Vec<Series>> {
    let text = crate::csv_safe::past_sep(text);
    let rows = csv_records(text, csv_detect(text))?;
    let bad = |row: usize, column: &str| {
        Error::new("error.badCsv")
            .with("row", row)
            .with("column", column)
    };
    let head = rows.first().ok_or_else(|| bad(1, "run"))?;
    let mut at = [0; 5];
    for (k, name) in ["run", "matrix", "concentration", "time", "area"]
        .into_iter()
        .enumerate()
    {
        at[k] = head
            .iter()
            .position(|(h, _)| h.trim().eq_ignore_ascii_case(name))
            .ok_or_else(|| bad(1, name))?;
    }
    let mut out: Vec<Series> = Vec::new();
    for (i, row) in rows.iter().enumerate().skip(1) {
        if row.iter().all(|c| c.0.trim().is_empty()) {
            continue;
        }
        let n = i + 1;
        let text = |k: usize| row.get(at[k]).map_or("", |c| c.0.trim());
        let number = |k: usize, name: &str| {
            text(k)
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| bad(n, name))
        };
        let id = crate::csv_safe::strip_guard(text(0));
        let matrix = MATRICES
            .iter()
            .position(|m| m.eq_ignore_ascii_case(text(1)))
            .ok_or_else(|| bad(n, "matrix"))?;
        let concentration = number(2, "concentration")?;
        if id.is_empty() || concentration <= 0.0 {
            return Err(bad(
                n,
                if id.is_empty() {
                    "run"
                } else {
                    "concentration"
                },
            ));
        }
        let (time, area) = (number(3, "time")?, number(4, "area")?);
        match out.iter_mut().find(|s| s.id == id) {
            Some(s) if s.matrix != matrix => return Err(bad(n, "matrix")),
            Some(s) if s.concentration != concentration => return Err(bad(n, "concentration")),
            Some(s) => {
                s.times.push(time);
                s.areas.push(area);
            }
            None => out.push(Series {
                id: id.into(),
                matrix,
                concentration,
                times: vec![time],
                areas: vec![area],
            }),
        }
    }
    Ok(out)
}

/// The standard error of `k` for `area = A exp(-k t)` with independent errors of one size, from the residuals and the slopes of the curve.
fn k_error(times: &[f64], areas: &[f64], k: f64) -> Option<f64> {
    let start = earliest(times);
    let shape: Vec<f64> = times.iter().map(|t| libm::exp(-k * (t - start))).collect();
    let sum = |f: &dyn Fn(usize) -> f64| psum(&(0..times.len()).map(f).collect::<Vec<_>>());
    let ee = sum(&|i| shape[i] * shape[i]);
    let a = sum(&|i| areas[i] * shape[i]) / ee;
    let slope = |i: usize| -a * (times[i] - start) * shape[i];
    let (es, ss) = (sum(&|i| shape[i] * slope(i)), sum(&|i| slope(i) * slope(i)));
    let information = ss - es * es / ee;
    let residual = sum(&|i| (areas[i] - a * shape[i]).powi(2)) / (times.len() as f64 - 2.0);
    // A curve with no scatter still carries the rounding of its areas.
    let se = libm::sqrt(residual / information).max(k * 1e-6);
    (information > 0.0 && se.is_finite() && se > 0.0).then_some(se)
}

fn rate_of(series: &Series, seed: u32) -> Option<RunRate> {
    let c = series.concentration;
    let start = initial_rate(&series.times, &series.areas, c, seed)?;
    let se = k_error(&series.times, &series.areas, start.rate / c)? * c;
    Some(RunRate {
        id: series.id.clone(),
        matrix: series.matrix,
        concentration: c,
        rate: start.rate,
        se,
        interval: start.interval,
    })
}

/// Rates per run, one saturation fit per matrix present and, with both and a known probe constant, their difference.
/// `probe_constant` is in the reciprocal of the units of concentration and time of the table; `source` says where it comes from.
pub fn chain<'a>(
    series: &[Series],
    maximum: Maximum,
    probe: Option<(f64, &'a str)>,
    seed: u32,
) -> Chain<'a> {
    let (mut runs, mut skipped) = (Vec::new(), Vec::new());
    for s in series {
        match rate_of(s, seed) {
            Some(r) => runs.push(r),
            None => skipped.push(s.id.clone()),
        }
    }
    let of = |matrix: usize| -> Vec<Run> {
        runs.iter()
            .filter(|r| r.matrix == matrix)
            .map(|r| Run {
                concentration: r.concentration,
                rate: r.rate,
                se: r.se,
            })
            .collect()
    };
    let (blank, sample) = (of(0), of(1));
    let contrast = probe.and_then(|(k, source)| compare(&blank, &sample, maximum, k, source));
    Chain {
        fits: [fit(&blank), fit(&sample)],
        contrast,
        runs,
        skipped,
    }
}

#[cfg(test)]
mod tests;
