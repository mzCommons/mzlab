//! The first-order falls behind the half-lives of `table.kinetic_class@1`, apart from its text: nearly all the time of the step. `falls_needed` lists the
//! series of points to fit, each once, any number of threads (`mzlab-cli`) or workers (the page) fit a share of them with `fall_of`, and the text is
//! written from the fits given in the order of the list. Every fit starts its own random numbers, so the text does not depend on the shares.

use std::collections::HashMap;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::kinetics::fit_decay;

/// Bootstrap resamples and seed of the interval of t1/2 (fixed: the same bytes on every run).
pub(crate) const N_BOOT: usize = 120;

/// The times and then the values of a series, as many of each.
pub type Points = Vec<f64>;
/// The half-life (min) of a fall and the ends of its 95 % interval, each not finite when there is none.
pub type Fall = [f64; 3];

/// The fall of a series.
pub fn fall_of(points: &[f64]) -> Fall {
    let (t, y) = points.split_at(points.len() / 2);
    let d = fit_decay(t, y, N_BOOT, 0);
    let ln2 = std::f64::consts::LN_2;
    let ci = d.get("k_ci").map(Value::arr).unwrap_or(&[]);
    let k = |i: usize| ci.get(i).and_then(Value::f64).unwrap_or(f64::NAN);
    let half = d.get("half_life").and_then(Value::f64);
    [half.unwrap_or(f64::NAN), ln2 / k(1), ln2 / k(0)]
}

/// Where the fall of a new series comes from.
enum Source {
    /// Fitted when it is met.
    Fit,
    /// Only listed.
    List(Vec<Points>),
    /// Fitted before, in the order of the list.
    Given(Vec<Fall>),
}

/// The falls met so far: rows with the same points have the same fit.
pub(crate) struct Falls {
    source: Source,
    known: HashMap<Vec<u64>, Fall>,
}

impl Falls {
    fn new(source: Source) -> Self {
        let known = HashMap::new();
        Self { source, known }
    }

    pub(crate) fn fit() -> Self {
        Self::new(Source::Fit)
    }

    pub(crate) fn list() -> Self {
        Self::new(Source::List(Vec::new()))
    }

    pub(crate) fn given(falls: Vec<Fall>) -> Self {
        Self::new(Source::Given(falls))
    }

    pub(crate) fn of(&mut self, t: &[f64], y: &[f64]) -> Fall {
        let points = [t, y].concat();
        let key: Vec<u64> = points.iter().map(|v| v.to_bits()).collect();
        let met = self.known.len();
        *self
            .known
            .entry(key)
            .or_insert_with(|| match &mut self.source {
                Source::Fit => fall_of(&points),
                Source::List(all) => {
                    all.push(points);
                    [f64::NAN; 3]
                }
                Source::Given(falls) => falls.get(met).copied().unwrap_or([f64::NAN; 3]),
            })
    }

    pub(crate) fn listed(self) -> Vec<Points> {
        match self.source {
            Source::List(all) => all,
            _ => Vec::new(),
        }
    }

    /// The falls given have to be those of the list: one each.
    pub(crate) fn check(&self) -> Result<()> {
        match &self.source {
            Source::Given(falls) if falls.len() != self.known.len() => Err(Error::new("error.io")),
            _ => Ok(()),
        }
    }
}
