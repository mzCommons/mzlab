//! The first-order fits of `quant.kinetics@1` apart from its text: `Job::needed` lists the series of points to fit, each once, any number of threads
//! (`mzlab-cli`) or workers (the page) fit a share of them, and `Job::finish` writes the text from the fits. Every fit starts its own random
//! numbers from the seed, so the text does not depend on the shares. Between workers the points go as numbers and the fits as JSON: both keep every bit.

use std::collections::{HashMap, HashSet};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::write;
use mzlab_core::kinetics::fit_decay;
use mzlab_core::pace::Pace;

use super::kinetics::{data_of, unfit, Job, Pt};
use super::kinetics_read::{settings, Set};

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
