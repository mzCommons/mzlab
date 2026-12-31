//! The design of a comparison: what its strata keep apart (the two polarities, different LC-MS methods), and the variable that changes
//! inside the units, where each unit is a path in time and the estimate is a repeated-measures rank correlation (as `rmcorr`, on the
//! ranks inside each unit). Repeats of one time are one observation; a variable that follows time gives no estimate.

use std::collections::BTreeMap;

use super::{mean, Descriptive, Point, Result1, Unit, PERMUTATIONS, SEED};
use mzlab_core::rng::Pcg64;
use mzlab_core::samples::{method_name, Sample};
use mzlab_core::stats::rankdata;

/// A path needs this many observations, and this many such paths where the variable moves, for an estimate.
pub const MIN_TIMES: usize = 3;
pub const MIN_PATHS: usize = 3;
/// At this rank correlation with time inside the units the variable cannot be told apart from time.
pub const FOLLOWS_TIME: f64 = 0.9;

/// What the strata keep apart: the text each sample adds to its stratum, and the words for the choices.
#[derive(Debug, Default)]
pub struct Apart {
    pub suffix: Vec<String>,
    pub polarities: bool,
    /// The methods found where there are several in one polarity; empty when there is one.
    pub methods: Vec<String>,
}

fn measured(s: &Sample) -> bool {
    matches!(s.kind.as_str(), "sample" | "t0")
}

fn polarity_word(p: Option<i8>) -> &'static str {
    match p {
        Some(p) if p > 0 => "positive",
        Some(_) => "negative",
        None => "polarity not stated",
    }
}

/// Instrument and method name as the file states them; empty for a file that states no method.
fn method_of(s: &Sample) -> (String, String) {
    let Some(d) = s.file_data.as_ref() else {
        return Default::default();
    };
    let method = method_name(&d.method);
    if method.is_empty() {
        return Default::default();
    }
    (d.instrument.trim().to_lowercase(), method)
}

pub fn apart(samples: &[Sample], methods_apart: bool) -> Apart {
    let mut out = Apart {
        suffix: vec![String::new(); samples.len()],
        ..Apart::default()
    };
    let has = |p: i8| {
        let mut all = samples.iter().filter(|s| measured(s));
        all.any(|s| s.polarity == Some(p))
    };
    out.polarities = has(1) && has(-1);
    if out.polarities {
        for (suffix, s) in out.suffix.iter_mut().zip(samples) {
            suffix.push('|');
            suffix.push_str(polarity_word(s.polarity));
        }
    }
    // the two polarities have methods of their own: compare methods inside one polarity
    let groups: &[Option<i8>] = if out.polarities {
        &[Some(1), Some(-1), None]
    } else {
        &[None]
    };
    for &group in groups {
        let rows: Vec<usize> = (0..samples.len())
            .filter(|&i| measured(&samples[i]))
            .filter(|&i| !out.polarities || samples[i].polarity == group)
            .collect();
        let mut stated: Vec<(String, String)> =
            rows.iter().map(|&i| method_of(&samples[i])).collect();
        stated.retain(|m| !m.1.is_empty());
        crate::sortc::slice_ord(&mut stated);
        stated.dedup();
        if stated.len() < 2 {
            continue;
        }
        let instruments = stated.iter().any(|m| m.0 != stated[0].0);
        let label = |m: &(String, String)| match m {
            (_, method) if method.is_empty() => "method not stated".to_string(),
            (instrument, method) if instruments => format!("method {method} on {instrument}"),
            (_, method) => format!("method {method}"),
        };
        out.methods.extend(stated.iter().map(label));
        if methods_apart {
            for &i in &rows {
                let word = label(&method_of(&samples[i]));
                out.suffix[i].push('|');
                out.suffix[i].push_str(&word);
            }
        }
    }
    out.methods.dedup();
    out
}

/// One observation of a unit: the samples of one time (or, without times, of one value of the variable).
#[derive(Clone, Copy)]
struct Seen {
    time: Option<f64>,
    x: f64,
    y: f64,
}

/// The samples of a unit by observation, each with its value of the variable and its response.
type ByObservation = BTreeMap<(bool, u64), Vec<(usize, f64, f64)>>;

fn key(samples: &[Sample], i: usize, x: f64) -> (bool, u64) {
    match samples[i].time_min {
        Some(t) => (false, t.to_bits()),
        None => (true, x.to_bits()),
    }
}

/// The observations of a unit for one response, in time order.
fn path(samples: &[Sample], u: &Unit, values: &[Option<f64>]) -> Vec<Seen> {
    let mut at = ByObservation::new();
    for &(i, x) in &u.rows {
        if let Some(y) = values.get(i).copied().flatten().filter(|v| v.is_finite()) {
            at.entry(key(samples, i, x)).or_default().push((i, x, y));
        }
    }
    let mut out: Vec<Seen> = at
        .into_values()
        .filter_map(|rows| {
            Some(Seen {
                time: samples[rows[0].0].time_min,
                x: mean(rows.iter().map(|r| r.1))?,
                y: mean(rows.iter().map(|r| r.2))?,
            })
        })
        .collect();
    let order = |s: &Seen| s.time.unwrap_or(s.x);
    crate::sortc::by(&mut out, |a, z| order(a).total_cmp(&order(z)));
    out
}

/// True when the variable takes more than one value inside more than half of the units observed more than once.
pub(super) fn changes_within(samples: &[Sample], units: &[Unit]) -> bool {
    let (mut repeated, mut changing) = (0, 0);
    for u in units {
        let mut keys: Vec<(bool, u64)> = u.rows.iter().map(|&(i, x)| key(samples, i, x)).collect();
        crate::sortc::slice_ord(&mut keys);
        keys.dedup();
        if keys.len() > 1 {
            repeated += 1;
            changing += usize::from(u.changes());
        }
    }
    changing * 2 > repeated
}

/// Ranks inside one unit, centred.
fn centred(v: impl Iterator<Item = f64>) -> Vec<f64> {
    let v: Vec<f64> = v.collect();
    let mut r = rankdata(&v);
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    r.iter_mut().for_each(|a| *a -= mean);
    r
}

fn sum_of_products(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn correlation(a: &[f64], b: &[f64]) -> Option<f64> {
    let length = libm::sqrt(sum_of_products(a, a) * sum_of_products(b, b));
    (length > 0.0).then(|| (sum_of_products(a, b) / length).clamp(-1.0, 1.0))
}

/// The orders inside one unit, by its place in the stratum and its length: shared by every row, different between units.
#[derive(Default)]
pub(super) struct Paths(BTreeMap<(usize, usize), Vec<Vec<usize>>>);

impl Paths {
    fn of(&mut self, place: usize, n: usize) -> &[Vec<usize>] {
        self.0.entry((place, n)).or_insert_with(|| {
            let mut g = Pcg64::new(SEED + 1 + place as u32);
            let random = (0..PERMUTATIONS).map(|_| g.permutation(n));
            std::iter::once((0..n).collect()).chain(random).collect()
        })
    }

    /// The points, the counts and the estimate of one response in one stratum.
    pub(super) fn fill(
        &mut self,
        r: &mut Result1,
        samples: &[Sample],
        members: &[&Unit],
        values: &[Option<f64>],
    ) {
        // the ranks of x, y and time of the units seen more than once, one after the other
        let (mut x, mut y, mut t) = (Vec::new(), Vec::new(), Vec::new());
        let mut lengths = Vec::new();
        let (mut moving, mut timed, mut flat) = (0, true, true);
        for u in members {
            let seen = path(samples, u, values);
            if seen.is_empty() {
                r.missing += 1;
                continue;
            }
            r.units += 1;
            r.points.extend(seen.iter().map(|s| Point {
                unit: u.name.clone(),
                x: s.x,
                y: s.y,
                time: s.time,
            }));
            if seen.len() < 2 {
                continue;
            }
            let changes = seen.iter().any(|s| s.x != seen[0].x);
            moving += usize::from(changes && seen.len() >= MIN_TIMES);
            flat &= seen.iter().all(|s| s.y == seen[0].y);
            timed &= seen.iter().all(|s| s.time.is_some());
            x.extend(centred(seen.iter().map(|s| s.x)));
            y.extend(centred(seen.iter().map(|s| s.y)));
            t.extend(centred(seen.iter().map(|s| s.time.unwrap_or(0.0))));
            lengths.push(seen.len());
        }
        r.time_rho = correlation(&x, &t).filter(|_| timed);
        r.descriptive = if x.iter().all(|a| *a == 0.0) && !x.is_empty() {
            Some(Descriptive::ConstantVariable)
        } else if moving < MIN_PATHS {
            Some(Descriptive::FewUnits)
        } else if flat {
            Some(Descriptive::ConstantResponse)
        } else if r.time_rho.is_some_and(|v| v.abs() >= FOLLOWS_TIME - 1e-12) {
            Some(Descriptive::FollowsTime)
        } else {
            None
        };
        if r.descriptive.is_some() {
            return;
        }
        let Some(rho) = correlation(&x, &y) else {
            return;
        };
        // shuffle y inside each unit: the sums of squares stay, so the sum of products decides
        let seen = sum_of_products(&x, &y).abs();
        let mut sums = vec![0.0f64; PERMUTATIONS + 1];
        let mut start = 0;
        for (place, &n) in lengths.iter().enumerate() {
            let (a, b) = (&x[start..start + n], &y[start..start + n]);
            for (sum, order) in sums.iter_mut().zip(self.of(place, n)) {
                *sum += a.iter().zip(order).map(|(a, &i)| a * b[i]).sum::<f64>();
            }
            start += n;
        }
        let reached = sums.iter().filter(|s| s.abs() >= seen - 1e-9).count();
        r.rho = Some(rho);
        r.p = Some(reached as f64 / sums.len() as f64);
        // the degrees of freedom of rmcorr: observations minus units minus one
        let df = x.len() as f64 - lengths.len() as f64 - 1.0;
        if rho.abs() < 1.0 - 1e-12 && df > 3.0 {
            let z = libm::atanh(rho);
            let half = 1.959963984540054 * libm::sqrt((1.0 + rho * rho / 2.0) / (df - 3.0));
            r.interval = Some([libm::tanh(z - half), libm::tanh(z + half)]);
        }
    }
}
