//! The first-order fits of `quant.kinetics@1` apart from its text: `Job::needed` lists the series of points to fit, each once, any number of threads
//! (`mzlab-cli`) or workers (the page) fit a share of them, and `Job::finish` writes the text from the fits. Every fit starts its own random
//! numbers from the seed, so the text does not depend on the shares. Between workers the points go as numbers and the fits as JSON: both keep every bit.

use std::collections::{HashMap, HashSet};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{num, opt, text, write, Obj};
use mzlab_core::kinetics::{at_fastest, fit_decay, DECAY_GRID};
use mzlab_core::pace::Pace;
use mzlab_core::stats::wspearman;

use super::kinetics::{File, Job, Pt};
use super::kinetics_read::{settings, Set};

/// Fewest distinct times a decay is fitted on; the engine calls a fit reliable from five points.
const MIN_TIMES: usize = 3;
/// Spearman rho of a flat-fitted series from which it is called rising (a formation, not a decay).
const RISING: f64 = 0.8;
/// The times and then the values of a series, as many of each.
pub type Points = Vec<f64>;

fn key(points: &[f64]) -> Vec<u64> {
    points.iter().map(|v| v.to_bits()).collect()
}

fn fit(points: &[f64], set: &Set) -> Value {
    let (t, y) = points.split_at(points.len() / 2);
    fit_decay(t, y, set.boot, set.seed)
}

/// The decays fitted so far: targets that read the same peaks have the same points, so the same fit.
#[derive(Default)]
pub(super) struct Known(HashMap<Vec<u64>, Value>);

impl Known {
    /// The fits of `points`, one each.
    pub(super) fn new(points: &[Points], fits: Vec<Value>) -> Result<Known> {
        if points.len() != fits.len() {
            return Err(Error::new("error.io"));
        }
        Ok(Known(points.iter().map(|p| key(p)).zip(fits).collect()))
    }

    pub(super) fn decay(&mut self, t: &[f64], y: &[f64], set: &Set) -> &Value {
        let points = [t, y].concat();
        let known = self.0.entry(key(&points));
        known.or_insert_with(|| fit(&points, set))
    }
}

/// The used points of one ion and series as `(times, values)`, the sorted distinct times and the head of the fit object.
pub(super) struct Data {
    pub(super) head: Obj,
    pub(super) t: Vec<f64>,
    pub(super) y: Vec<f64>,
    pub(super) times: Vec<f64>,
}

/// `1 - sse / sst` of the values `y`, `null` when they do not vary.
pub(super) fn r2_of(y: &[f64], sse: f64) -> Value {
    let mean = y.iter().sum::<f64>() / y.len() as f64;
    let sst: f64 = y.iter().map(|v| (v - mean) * (v - mean)).sum();
    opt((sst > 0.0).then(|| 1.0 - sse / sst))
}

/// Why nothing is fitted (too few times or no signal), `None` when a fit can run.
pub(super) fn unfit(times: &[f64], y: &[f64]) -> Option<&'static str> {
    if times.len() < MIN_TIMES {
        Some("too_few_times")
    } else if y.iter().all(|v| *v <= 0.0) {
        Some("no_signal")
    } else {
        None
    }
}

pub(super) fn data_of(id: &str, sr: &str, pts: &[&Pt], files: &[File]) -> Data {
    let used: Vec<&&Pt> = pts.iter().filter(|p| p.y.is_some()).collect();
    let (t, y): (Vec<f64>, Vec<f64>) = used
        .iter()
        .map(|p| (files[p.file].time.unwrap_or(0.0), p.y.unwrap_or(0.0)))
        .unzip();
    let mut times = t.clone();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let forced = used.iter().filter(|p| p.state == "forced").count();
    let missing = pts
        .iter()
        .filter(|p| p.area.is_none() && p.out != Some("no_uv_peak"))
        .count();
    let head = Obj::new()
        .put("id", text(id))
        .put("series", text(sr))
        .i("n", used.len() as i64)
        .i("n_forced", forced as i64)
        .i("n_missing", missing as i64);
    Data { head, t, y, times }
}

pub(super) fn fit_json(
    id: &str,
    sr: &str,
    pts: &[&Pt],
    files: &[File],
    set: &Set,
    known: &mut Known,
) -> (Value, Vec<&'static str>) {
    let Data { head, t, y, times } = data_of(id, sr, pts, files);
    if let Some(why) = unfit(&times, &y) {
        return (head.put("error", text(why)).done(), vec!["notFitted"]);
    }
    let f = known.decay(&t, &y, set);
    let get = |k: &str| f.get(k).and_then(Value::f64).unwrap_or(f64::NAN);
    let (k, sse) = (get("k"), get("sse"));
    let rho = wspearman(&t, &y, None);
    let fast = at_fastest(&t, k, DECAY_GRID);
    let note = if fast {
        "too_fast"
    } else if k > 0.0 {
        ""
    } else if rho >= RISING {
        "rising"
    } else {
        "k_zero"
    };
    let reliable = f.get("reliable").and_then(Value::bool).unwrap_or(false);
    let o = head
        .put("times", Value::Arr(times.iter().map(|v| num(*v)).collect()))
        .n("A", get("A"))
        .n("k", k)
        .put("k_ci", f.get("k_ci").cloned().unwrap_or(Value::Null))
        .n("half_life", get("half_life"))
        .n("sse", sse)
        .put("r2", r2_of(&y, sse))
        .n("spearman_time", rho)
        .b("reliable", reliable)
        .put("note", text(note));
    let zero = f.get("t_zero").and_then(Value::f64);
    let o = match zero {
        Some(z) => o.n("t_zero", z).done(),
        None => o.done(),
    };
    let flags = [
        (k <= 0.0, "noDecay"),
        (fast, "tooFast"),
        (!reliable, "fewPoints"),
        (zero.is_some(), "lateStart"),
    ];
    (o, flags.iter().filter(|c| c.0).map(|c| c.1).collect())
}

impl Job {
    /// The points of ion `i` in the series `sr`.
    pub(super) fn own(&self, i: usize, sr: &str) -> Vec<&Pt> {
        let per_ion = self.pts.len() / self.ids.len().max(1);
        let own = &self.pts[i * per_ion..(i + 1) * per_ion];
        own.iter().filter(|p| p.series == sr).collect()
    }

    /// The points of every first-order fit, in the order of the table; equal ones once. The products are not here: they wait for the k of the parent.
    pub fn needed(&self) -> Vec<Points> {
        let (mut out, mut seen) = (Vec::new(), HashSet::new());
        for (i, id) in self.ids.iter().enumerate() {
            if self.set.products.contains(id) {
                continue;
            }
            for sr in &self.series {
                let d = data_of(id, sr, &self.own(i, sr), &self.files);
                let points = [&d.t[..], &d.y].concat();
                if unfit(&d.times, &d.y).is_none() && seen.insert(key(&points)) {
                    out.push(points);
                }
            }
        }
        out
    }

    /// The fits of a share of `needed`.
    pub fn fit(&self, share: &[Points]) -> Vec<Value> {
        share.iter().map(|p| fit(p, &self.set)).collect()
    }
}

/// `needed` as one list of numbers: before each series the count of its numbers.
pub fn pack(points: &[Points]) -> Vec<f64> {
    let one = |p: &Points| std::iter::once(p.len() as f64).chain(p.clone());
    points.iter().flat_map(one).collect()
}

/// The fits of a share cut from `pack`, as JSON; `tell(done, total)` counts its numbers, at most once per 1 %.
pub fn fit_packed(
    params: &[(String, Value)],
    share: &[f64],
    tell: &mut dyn FnMut(usize, usize),
) -> Result<String> {
    let set = settings(params)?;
    let (mut left, mut fits, mut pace) = (share, Vec::new(), Pace::new(tell));
    while let Some((n, rest)) = left.split_first() {
        pace.at(share.len() - left.len(), share.len());
        let cut = rest.split_at_checked(*n as usize);
        let (points, after) = cut.ok_or_else(|| Error::new("error.io"))?;
        fits.push(fit(points, &set));
        left = after;
    }
    Ok(write(&Value::Arr(fits)))
}

/// The fits of every share of `fit_packed`, in order.
pub fn joined(shares: &[String]) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    for s in shares {
        match parse(s.as_bytes())? {
            Value::Arr(fits) => all.extend(fits),
            _ => return Err(Error::new("error.io")),
        }
    }
    Ok(all)
}
