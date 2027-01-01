//! One response of many features against one experimental variable, with the independent unit counted once. A unit is what the table
//! names (`reactor_id` unless another column is given) inside its experiment; repeats and times of a unit never add to `n`, strata
//! (condition, phase, polarity and method) are never pooled, and what cannot carry an estimate stays descriptive with its reason.
//! A variable that changes inside the units is read as a path of each unit (`covariate_design`).

use std::collections::BTreeMap;

use crate::stat::benjamini_hochberg;
use mzlab_core::rng::Pcg64;
use mzlab_core::samples::{Cell, Sample};
use mzlab_core::stats::rankdata;

#[path = "covariate_design.rs"]
mod design;
pub use design::{FOLLOWS_TIME, MIN_PATHS, MIN_TIMES};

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
    Reinjection,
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
    /// The time of the observation, only for a variable that changes inside the units.
    pub time: Option<f64>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Descriptive {
    FewUnits,
    ConstantVariable,
    ConstantResponse,
    /// The units were not sampled at the same times, so the variable cannot be told apart from time.
    TimesDiffer,
    /// Inside the units the variable rises or falls with time, so the two cannot be told apart.
    FollowsTime,
}

#[derive(Debug)]
pub struct Result1 {
    pub id: String,
    pub stratum: String,
    /// Every unit with a response, in unit order; a variable that changes inside the units gives one point per time.
    pub points: Vec<Point>,
    /// The independent sample count: the units with a response.
    pub units: usize,
    /// Of a variable that changes inside the units: its rank correlation with time inside them.
    pub time_rho: Option<f64>,
    /// Units of the stratum without a response of this feature.
    pub missing: usize,
    pub descriptive: Option<Descriptive>,
    pub rho: Option<f64>,
    /// Of a category: the share of the rank variance between the categories (Kruskal-Wallis H / (n - 1)).
    pub effect: Option<f64>,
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
    /// The values of a text variable, sorted; a point's `x` is the place here. Empty for a number.
    pub categories: Vec<String>,
    /// The variable changes inside most units: each unit is read as a path, not as one point.
    pub within: bool,
    /// What the strata keep apart besides condition and phase.
    pub apart: design::Apart,
}

struct Unit {
    stratum: String,
    name: String,
    /// The variable of each sample of the unit, by sample index.
    rows: Vec<(usize, f64)>,
    /// Sample indices by minutes (bits of the number; `None` = no time).
    times: BTreeMap<Option<u64>, Vec<usize>>,
}

impl Unit {
    fn changes(&self) -> bool {
        self.rows.iter().any(|r| r.1 != self.rows[0].1)
    }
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

/// The values of a text variable among the samples, sorted; empty for a number column.
fn categories(samples: &[Sample], variable: &str) -> Vec<String> {
    let mut found: Vec<String> = samples
        .iter()
        .filter_map(|s| match s.extra_of(variable) {
            Some(Cell::Text(t)) if !t.is_empty() && variable != "concentration" => Some(t.clone()),
            _ => None,
        })
        .collect();
    crate::sortc::slice_ord(&mut found);
    found.dedup();
    found
}

/// The number of the variable in one sample: its value, or the place of its category.
fn x_of(s: &Sample, variable: &str, categories: &[String]) -> Option<f64> {
    if categories.is_empty() {
        return number_of(s, variable);
    }
    let Some(Cell::Text(t)) = s.extra_of(variable) else {
        return None;
    };
    categories.iter().position(|c| c == t).map(|i| i as f64)
}

/// The units with their samples, the samples left out for every response, and whether the variable changes inside most units.
fn units(
    samples: &[Sample],
    variable: &str,
    unit: &str,
    categories: &[String],
    suffix: &[String],
) -> (Vec<Unit>, Vec<(usize, Excluded)>, bool) {
    let mut excluded = Vec::new();
    let mut found: BTreeMap<(String, String), Vec<(usize, f64)>> = BTreeMap::new();
    for (i, s) in samples.iter().enumerate() {
        let name = text_of(s, unit);
        let why = if s.kind == "reinjection" {
            Excluded::Reinjection
        } else if !matches!(s.kind.as_str(), "sample" | "t0") {
            Excluded::Control
        } else if !s.phase.is_empty() && !s.phase_confirmed {
            Excluded::UnconfirmedPhase
        } else if name.is_empty() {
            Excluded::NoUnit
        } else if let Some(x) = x_of(s, variable, categories) {
            let condition = match s.condition_id.as_str() {
                "" => &s.group,
                id => id,
            };
            let stratum = format!("{condition}|{}{}", s.phase, suffix[i]);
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
        let mut times: BTreeMap<Option<u64>, Vec<usize>> = BTreeMap::new();
        for &(i, _) in &rows {
            let time = samples[i].time_min.map(f64::to_bits);
            times.entry(time).or_default().push(i);
        }
        let name = name.trim_start_matches('|').to_string();
        out.push(Unit {
            stratum,
            name,
            rows,
            times,
        });
    }
    let within = categories.is_empty() && design::changes_within(samples, &out);
    if !within {
        out.retain(|u| {
            if u.changes() {
                let rows = u.rows.iter();
                excluded.extend(rows.map(|r| (r.0, Excluded::VariableChangesWithinUnit)));
            }
            !u.changes()
        });
    }
    crate::sortc::by(&mut excluded, |a, b| a.0.cmp(&b.0));
    (out, excluded, within)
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

fn estimate(r: &mut Result1, orders: &mut Orders, category: bool) {
    let n = r.points.len();
    let x: Vec<f64> = r.points.iter().map(|p| p.x).collect();
    let y: Vec<f64> = r.points.iter().map(|p| p.y).collect();
    let constant = |v: &[f64]| v.iter().all(|a| *a == v[0]);
    // a category with one unit cannot be told apart from that unit
    let lone = category && x.iter().any(|a| x.iter().filter(|b| *b == a).count() < 2);
    r.units = n;
    r.descriptive = r
        .descriptive
        .or(if n < MIN_UNITS || (lone && !constant(&x)) {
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
    if category {
        compare_groups(r, &x, &unit_ranks(&y), orders.of(n));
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

/// Kruskal-Wallis by permutation. `ranks` are centred and of unit length, so the sum over the categories of (sum of ranks)^2 / size is H / (n - 1),
/// ties corrected.
fn compare_groups(r: &mut Result1, x: &[f64], ranks: &[f64], orders: &[Vec<usize>]) {
    let mut groups: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (i, a) in x.iter().enumerate() {
        groups.entry(a.to_bits()).or_default().push(i);
    }
    let between = |order: &[usize]| {
        groups
            .values()
            .map(|g| {
                let sum: f64 = g.iter().map(|&i| ranks[order[i]]).sum();
                sum * sum / g.len() as f64
            })
            .sum::<f64>()
    };
    let seen = between(&(0..x.len()).collect::<Vec<_>>());
    let reached = orders.iter().filter(|o| between(o) >= seen - 1e-12).count();
    r.effect = Some(seen.min(1.0));
    r.p = Some(reached as f64 / orders.len() as f64);
}

/// Each response against `variable`, per stratum, with `unit` naming the column of the independent unit (empty = `reactor_id`).
/// Two polarities are never pooled; `methods_apart` keeps different LC-MS methods in strata of their own.
pub fn compare(
    samples: &[Sample],
    variable: &str,
    unit: &str,
    methods_apart: bool,
    responses: &[Response],
) -> Report {
    let unit = if unit.is_empty() { "reactor_id" } else { unit };
    let categories = categories(samples, variable);
    let apart = design::apart(samples, methods_apart);
    let (units, excluded, within) = units(samples, variable, unit, &categories, &apart.suffix);
    let mut strata: BTreeMap<&str, Vec<&Unit>> = BTreeMap::new();
    for u in &units {
        strata.entry(&u.stratum).or_default().push(u);
    }
    let (mut results, mut orders) = (Vec::new(), Orders::default());
    let mut paths = design::Paths::default();
    for response in responses {
        for (stratum, members) in &strata {
            let mut r = Result1 {
                id: response.id.to_string(),
                stratum: stratum.to_string(),
                points: Vec::new(),
                units: 0,
                time_rho: None,
                missing: 0,
                descriptive: None,
                rho: None,
                effect: None,
                interval: None,
                p: None,
                q: None,
            };
            if within {
                paths.fill(&mut r, samples, members, response.values);
                results.push(r);
                continue;
            }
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
                    x: u.rows[0].1,
                    y,
                    time: None,
                });
            }
            estimate(&mut r, &mut orders, !categories.is_empty());
            results.push(r);
        }
    }
    let p: Vec<f64> = results.iter().map(|r| r.p.unwrap_or(f64::NAN)).collect();
    for (r, q) in results.iter_mut().zip(benjamini_hochberg(&p)) {
        r.q = q.is_finite().then_some(q);
    }
    Report {
        excluded,
        results,
        categories,
        within,
        apart,
    }
}

#[cfg(test)]
#[path = "covariate_tests.rs"]
mod tests;
