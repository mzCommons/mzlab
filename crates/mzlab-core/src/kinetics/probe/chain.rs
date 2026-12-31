//! From raw areas to the matrix scavenging: each run of a table of times and areas gives an initial rate with its
//! standard error, the rates of a matrix give the saturation fit, and blank and sample give the contrast.

use super::super::{earliest, psum};
use super::contrast::{compare, Contrast, Maximum};
use super::curve::{fit, Fit, Run};
use super::initial_rate;
use crate::error::{Error, Result};
use crate::samples::{csv_detect, csv_records, Cells};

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

/// The initial rate of one run. `se` is the asymptotic standard error of the decay fit, with the scatter of all runs, times the concentration.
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

/// The runs of a table, and how many of its points had no area in the joined table (left out).
#[derive(Debug)]
pub struct Table {
    pub series: Vec<Series>,
    pub missing: usize,
}

fn bad(row: usize, column: &str) -> Error {
    Error::new("error.badCsv")
        .with("row", row)
        .with("column", column)
}

/// Where each named column is in the header.
fn columns(head: Option<&Cells>, names: [&str; 5]) -> Result<[usize; 5]> {
    let head = head.ok_or_else(|| bad(1, names[0]))?;
    let mut at = [0; 5];
    for (k, name) in names.into_iter().enumerate() {
        at[k] = head
            .iter()
            .position(|(h, _)| h.trim().eq_ignore_ascii_case(name))
            .ok_or_else(|| bad(1, name))?;
    }
    Ok(at)
}

/// Reads `run`, `matrix` (blank or sample), `concentration`, `time`, `area`; one row per point, the runs in the order they first appear.
pub fn read(text: &str) -> Result<Vec<Series>> {
    read_table(text, None).map(|t| t.series)
}

/// The area of a file in the joined table.
pub type AreaOf<'a> = dyn Fn(&str) -> Option<f64> + 'a;

/// As `read`; with `areas` the column `area` is replaced by `file`, whose area the caller looks up.
pub fn read_table(text: &str, areas: Option<&AreaOf>) -> Result<Table> {
    let text = crate::csv_safe::past_sep(text);
    let rows = csv_records(text, csv_detect(text))?;
    let last = if areas.is_some() { "file" } else { "area" };
    let at = columns(
        rows.first(),
        ["run", "matrix", "concentration", "time", last],
    )?;
    let mut out: Vec<Series> = Vec::new();
    let mut missing = 0;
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
        let time = number(3, "time")?;
        let area = match areas {
            None => number(4, "area")?,
            Some(area_of) => match area_of(crate::csv_safe::strip_guard(text(4))) {
                Some(a) => a,
                None => {
                    missing += 1;
                    continue;
                }
            },
        };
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
    Ok(Table {
        series: out,
        missing,
    })
}

/// What a decay fit says about its own scatter, areas taken relative to the largest of the run.
struct Scatter {
    /// Sum of the squared residuals.
    residual: f64,
    /// Points less the two constants of the curve.
    free: usize,
    /// Information on `k` per unit of area variance.
    information: f64,
}

/// `area = A exp(-k t)` with independent errors of one size: the residuals and the slopes of the curve.
fn scatter(times: &[f64], areas: &[f64], k: f64) -> Scatter {
    let start = earliest(times);
    let peak = areas.iter().copied().fold(0.0, f64::max);
    let shape: Vec<f64> = times.iter().map(|t| libm::exp(-k * (t - start))).collect();
    let sum = |f: &dyn Fn(usize) -> f64| psum(&(0..times.len()).map(f).collect::<Vec<_>>());
    let ee = sum(&|i| shape[i] * shape[i]);
    let a = sum(&|i| areas[i] / peak * shape[i]) / ee;
    let slope = |i: usize| -a * (times[i] - start) * shape[i];
    let (es, ss) = (sum(&|i| shape[i] * slope(i)), sum(&|i| slope(i) * slope(i)));
    Scatter {
        residual: sum(&|i| (areas[i] / peak - a * shape[i]).powi(2)),
        free: times.len() - 2,
        information: ss - es * es / ee,
    }
}

/// The rates of the runs with a usable decay. The scatter is pooled over all of them: one run of a few points says little about its own noise, and
/// a run that happens to lie on its curve would then take all the weight. So the noise relative to the largest area is assumed the same in every run.
fn rates(series: &[Series], seed: u32) -> (Vec<RunRate>, Vec<String>) {
    let (mut found, mut skipped) = (Vec::new(), Vec::new());
    for s in series {
        match initial_rate(&s.times, &s.areas, s.concentration, seed) {
            Some(start) => {
                let fit = scatter(&s.times, &s.areas, start.rate / s.concentration);
                found.push((s, start, fit));
            }
            None => skipped.push(s.id.clone()),
        }
    }
    let free: usize = found.iter().map(|f| f.2.free).sum();
    let variance = psum(&found.iter().map(|f| f.2.residual).collect::<Vec<_>>()) / free as f64;
    let mut runs = Vec::new();
    for (s, start, fit) in found {
        // A curve with no scatter still carries the rounding of its areas.
        let se = libm::sqrt(variance / fit.information) * s.concentration;
        let se = se.max(start.rate * 1e-6);
        if fit.information > 0.0 && se.is_finite() {
            runs.push(RunRate {
                id: s.id.clone(),
                matrix: s.matrix,
                concentration: s.concentration,
                rate: start.rate,
                se,
                interval: start.interval,
            });
        } else {
            skipped.push(s.id.clone());
        }
    }
    (runs, skipped)
}

/// Rates per run, one saturation fit per matrix present and, with both and a known probe constant, their difference.
/// `probe_constant` is in the reciprocal of the units of concentration and time of the table; `source` says where it comes from.
pub fn chain<'a>(
    series: &[Series],
    maximum: Maximum,
    probe: Option<(f64, &'a str)>,
    seed: u32,
) -> Chain<'a> {
    let (runs, skipped) = rates(series, seed);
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
