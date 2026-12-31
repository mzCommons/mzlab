//! One response of many features against one experimental variable, with the independent unit counted once. A unit is what the table
//! names (`reactor_id` unless another column is given) inside its experiment; repeats and times of a unit never add to `n`, strata
//! (condition and phase) are never pooled, and what cannot carry an estimate stays descriptive with its reason.

use std::collections::BTreeMap;

use crate::stat::benjamini_hochberg;
use mzlab_core::rng::Pcg64;
use mzlab_core::samples::{Cell, Sample};
use mzlab_core::stats::rankdata;

/// Units below this give no estimate: with four, the smallest two-sided p of a rank correlation is 0.083.
pub const MIN_UNITS: usize = 5;
const PERMUTATIONS: usize = 9999;
const SEED: u32 = 9070;

/// The values of one feature, one per sample and in their order; `None` where the sample has no measurement.
pub struct Response<'a> {
    pub id: &'a str,
    pub values: &'a [Option<f64>],
}

/// Why a sample is left out of every response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Excluded {
    Control,
    UnconfirmedPhase,
    NoUnit,
    NoVariable,
    VariableChangesWithinUnit,
}

#[derive(Debug, PartialEq)]
pub struct Point {
    pub unit: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Descriptive {
    FewUnits,
    ConstantVariable,
    ConstantResponse,
    /// The units were not sampled at the same times, so the variable cannot be told apart from time.
    TimesDiffer,
}

#[derive(Debug)]
pub struct Result1 {
    pub id: String,
    pub stratum: String,
    /// Every unit with a response, in unit order; `points.len()` is the independent sample count.
    pub points: Vec<Point>,
    /// Units of the stratum without a response of this feature.
    pub missing: usize,
    pub descriptive: Option<Descriptive>,
    pub rho: Option<f64>,
    /// Approximate 95 % interval (Fisher z); none at a perfect rank order.
    pub interval: Option<[f64; 2]>,
    pub p: Option<f64>,
    /// Benjamini-Hochberg over every estimate of the call.
    pub q: Option<f64>,
}

#[derive(Debug)]
pub struct Report {
    /// Index of the sample and the reason, in sample order.
    pub excluded: Vec<(usize, Excluded)>,
    pub results: Vec<Result1>,
}

struct Unit {
    stratum: String,
    name: String,
    x: f64,
    /// Sample indices by minutes (bits of the number; `None` = no time).
    times: BTreeMap<Option<u64>, Vec<usize>>,
}

fn text_of(s: &Sample, column: &str) -> String {
    match column {
        "reactor_id" => s.reactor_id.clone(),
        "sample_id" => s.sample_id.clone(),
        "group" => s.group.clone(),
        name => match s.extra_of(name) {
            Some(Cell::Text(t)) => t.clone(),
            Some(Cell::Number(n)) => n.to_string(),
            None => String::new(),
        },
    }
}

fn number_of(s: &Sample, variable: &str) -> Option<f64> {
    match variable {
        "concentration" => s.conc,
        name => match s.extra_of(name) {
            Some(Cell::Number(n)) => Some(*n),
            _ => None,
        },
    }
    .filter(|v| v.is_finite())
}

fn units(samples: &[Sample], variable: &str, unit: &str) -> (Vec<Unit>, Vec<(usize, Excluded)>) {
    let mut excluded = Vec::new();
    let mut found: BTreeMap<(String, String), Vec<(usize, f64)>> = BTreeMap::new();
    for (i, s) in samples.iter().enumerate() {
        let name = text_of(s, unit);
        let why = if !matches!(s.kind.as_str(), "sample" | "t0") {
            Excluded::Control
        } else if !s.phase.is_empty() && !s.phase_confirmed {
            Excluded::UnconfirmedPhase
        } else if name.is_empty() {
            Excluded::NoUnit
        } else if let Some(x) = number_of(s, variable) {
            let condition = match s.condition_id.as_str() {
                "" => &s.group,
                id => id,
            };
            let stratum = format!("{condition}|{}", s.phase);
            let name = format!("{}|{name}", s.experiment_id);
            found.entry((stratum, name)).or_default().push((i, x));
            continue;
        } else {
            Excluded::NoVariable
        };
        excluded.push((i, why));
    }
    let mut out = Vec::new();
    for ((stratum, name), rows) in found {
        if rows.iter().any(|r| r.1 != rows[0].1) {
            excluded.extend(
                rows.iter()
                    .map(|r| (r.0, Excluded::VariableChangesWithinUnit)),
            );
            continue;
        }
        let mut times: BTreeMap<Option<u64>, Vec<usize>> = BTreeMap::new();
        for &(i, _) in &rows {
            let time = samples[i].time_min.map(f64::to_bits);
            times.entry(time).or_default().push(i);
        }
        let name = name.trim_start_matches('|').to_string();
        out.push(Unit {
            stratum,
            name,
            x: rows[0].1,
            times,
        });
    }
    crate::sortc::by(&mut excluded, |a, b| a.0.cmp(&b.0));
    (out, excluded)
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (mut sum, mut n) = (0.0, 0u32);
    for v in values.filter(|v| v.is_finite()) {
        sum += v;
        n += 1;
    }
    (n > 0).then(|| sum / f64::from(n))
}

/// The mean over the times of the mean over the injections of each time: a repeated injection weighs nothing more.
fn response_of(u: &Unit, values: &[Option<f64>]) -> Option<(f64, Vec<Option<u64>>)> {
    let mut at = Vec::new();
    let per_time = u.times.iter().filter_map(|(time, rows)| {
        let m = mean(
            rows.iter()
                .filter_map(|&i| values.get(i).copied().flatten()),
        )?;
        at.push(*time);
        Some(m)
    });
    let y = mean(per_time)?;
    Some((y, at))
}

/// The orders of `n` units a p-value counts: all of them up to 7, else the identity plus random ones. One list per `n`, shared by every row.
#[derive(Default)]
struct Orders(BTreeMap<usize, Vec<Vec<usize>>>);

impl Orders {
    fn of(&mut self, n: usize) -> &[Vec<usize>] {
        self.0.entry(n).or_insert_with(|| {
            if n <= 7 {
                all_orders(n)
            } else {
                let mut g = Pcg64::new(SEED);
                let random = (0..PERMUTATIONS).map(|_| g.permutation(n));
                std::iter::once((0..n).collect()).chain(random).collect()
            }
        })
    }
}

fn all_orders(n: usize) -> Vec<Vec<usize>> {
    (0..n).fold(vec![Vec::new()], |orders, k| {
        orders
            .iter()
            .flat_map(|o: &Vec<usize>| {
                (0..=o.len()).map(move |at| {
                    let mut next = o.clone();
                    next.insert(at, k);
                    next
                })
            })
            .collect()
    })
}

/// Ranks minus their mean, scaled to unit length, so that a correlation is a dot product.
fn unit_ranks(v: &[f64]) -> Vec<f64> {
    let mut r = rankdata(v);
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    r.iter_mut().for_each(|a| *a -= mean);
    let length = libm::sqrt(r.iter().map(|a| a * a).sum::<f64>());
    r.iter_mut().for_each(|a| *a /= length);
    r
}

fn estimate(r: &mut Result1, orders: &mut Orders) {
    let n = r.points.len();
    let x: Vec<f64> = r.points.iter().map(|p| p.x).collect();
    let y: Vec<f64> = r.points.iter().map(|p| p.y).collect();
    let constant = |v: &[f64]| v.iter().all(|a| *a == v[0]);
    r.descriptive = r.descriptive.or(if n < MIN_UNITS {
        Some(Descriptive::FewUnits)
    } else if constant(&x) {
        Some(Descriptive::ConstantVariable)
    } else if constant(&y) {
        Some(Descriptive::ConstantResponse)
    } else {
        None
    });
    if r.descriptive.is_some() {
        return;
    }
    let (a, b) = (unit_ranks(&x), unit_ranks(&y));
    let dot = |order: &[usize]| a.iter().zip(order).map(|(a, &i)| a * b[i]).sum::<f64>();
    let all = orders.of(n);
    let rho = dot(&(0..n).collect::<Vec<_>>()).clamp(-1.0, 1.0);
    let reached = all.iter().filter(|o| dot(o).abs() >= rho.abs() - 1e-12);
    r.rho = Some(rho);
    r.p = Some(reached.count() as f64 / all.len() as f64);
    if rho.abs() < 1.0 - 1e-12 {
        // Bonett and Wright's standard error of a rank correlation on the z scale.
        let z = libm::atanh(rho);
        let half = 1.959963984540054 * libm::sqrt((1.0 + rho * rho / 2.0) / (n as f64 - 3.0));
        r.interval = Some([libm::tanh(z - half), libm::tanh(z + half)]);
    }
}

/// Each response against `variable`, per stratum, with `unit` naming the column of the independent unit (empty = `reactor_id`).
pub fn compare(samples: &[Sample], variable: &str, unit: &str, responses: &[Response]) -> Report {
    let unit = if unit.is_empty() { "reactor_id" } else { unit };
    let (units, excluded) = units(samples, variable, unit);
    let mut strata: BTreeMap<&str, Vec<&Unit>> = BTreeMap::new();
    for u in &units {
        strata.entry(&u.stratum).or_default().push(u);
    }
    let (mut results, mut orders) = (Vec::new(), Orders::default());
    for response in responses {
        for (stratum, members) in &strata {
            let mut r = Result1 {
                id: response.id.to_string(),
                stratum: stratum.to_string(),
                points: Vec::new(),
                missing: 0,
                descriptive: None,
                rho: None,
                interval: None,
                p: None,
                q: None,
            };
            let mut schedule: Option<Vec<Option<u64>>> = None;
            for u in members {
                let Some((y, at)) = response_of(u, response.values) else {
                    r.missing += 1;
                    continue;
                };
                if schedule.get_or_insert_with(|| at.clone()) != &at {
                    r.descriptive = Some(Descriptive::TimesDiffer);
                }
                r.points.push(Point {
                    unit: u.name.clone(),
                    x: u.x,
                    y,
                });
            }
            estimate(&mut r, &mut orders);
            results.push(r);
        }
    }
    let p: Vec<f64> = results.iter().map(|r| r.p.unwrap_or(f64::NAN)).collect();
    for (r, q) in results.iter_mut().zip(benjamini_hochberg(&p)) {
        r.q = q.is_finite().then_some(q);
    }
    Report { excluded, results }
}

#[cfg(test)]
#[path = "covariate_tests.rs"]
mod tests;
