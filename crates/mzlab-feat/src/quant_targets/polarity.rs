//! Files with polarity switching in `quant.targets`. A target that names no polarity is read in the scans of each (`mzlab_core::polturn`: a trace of both is
//! cut at every scan of the other), then the whole run keeps one for it, the one with the larger peaks over the standards (else the samples), so its
//! areas compare file by file.

use mzlab_core::polturn::{sign, taller};
use mzlab_core::samples::table_kind_of_name;

use super::run::{Choice, Row};
use super::targets::Target;

/// The rows of one file in the order of the targets, and the negative ones of the targets read in both polarities.
pub(crate) struct Sides {
    pub(super) rows: Vec<Option<Row>>,
    pub(super) negative: Option<Vec<Option<Row>>>,
}

impl Sides {
    pub fn new(targets: &[Target], both: bool) -> Sides {
        let none = || vec![None; targets.len()];
        Sides {
            rows: none(),
            negative: both.then(none),
        }
    }

    pub fn both(&self) -> bool {
        self.negative.is_some()
    }

    /// Every row read, in either polarity.
    pub fn all(&self) -> impl Iterator<Item = &Row> {
        let negative = self.negative.iter().flatten();
        self.rows.iter().chain(negative).flatten()
    }

    /// The row of target `i` already read in `pol`, to add to it.
    pub fn row_mut(&mut self, i: usize, free: bool, pol: Option<i8>) -> Option<&mut Row> {
        match &mut self.negative {
            Some(n) if free && pol == Some(-1) => n[i].as_mut(),
            _ => self.rows[i].as_mut(),
        }
    }

    /// The row of target `i` (`free`: it names no polarity) read in `pol`.
    pub fn put(&mut self, i: usize, free: bool, pol: Option<i8>, row: Row) {
        match &mut self.negative {
            Some(n) if free && pol == Some(-1) => n[i] = Some(row),
            _ => self.rows[i] = Some(row),
        }
    }

    /// The rows of the run, with the polarity `taken` for each target.
    pub fn take(self, taken: Option<&[i8]>) -> Vec<Row> {
        let mut rows = self.rows;
        if let (Some(negative), Some(taken)) = (self.negative, taken) {
            for ((row, other), side) in rows.iter_mut().zip(negative).zip(taken) {
                if *side < 0 && other.is_some() {
                    *row = other;
                }
            }
        }
        rows.into_iter().flatten().collect()
    }
}

/// What a file says of the polarity of a target: a standard before a sample, a blank nothing (it can hold a contaminant of the other polarity).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Voice {
    Standard,
    Sample,
    Blank,
}

/// The voice of every file: the standards the run was given, else the ones the names tell.
pub(super) fn voices(names: &[String], blank: &[bool], standard: &[bool]) -> Vec<Voice> {
    let given = standard.contains(&true);
    let says = |k: usize| {
        if blank[k] {
            Voice::Blank
        } else if standard[k]
            || !given && matches!(table_kind_of_name(&names[k]), "std" | "calibration")
        {
            Voice::Standard
        } else {
            Voice::Sample
        }
    };
    (0..names.len()).map(says).collect()
}

/// The polarity of every target (used for those that name none), or `None` when no file was read in both: the one with the larger peaks over the
/// standards, or over the samples for a target the standards do not hold, so that a matrix peak of the other polarity cannot turn a calibration over.
pub(super) fn choose<'a>(
    targets: &[Target],
    voices: &[Voice],
    files: impl Iterator<Item = &'a Sides>,
) -> Option<Vec<i8>> {
    // the heights by polarity: detected in the standards, detected in the samples, then any peak of the two
    let mut sums = vec![[[0.0f64; 2]; 4]; targets.len()];
    let mut any = false;
    for (f, voice) in files.zip(voices) {
        let Some(negative) = &f.negative else {
            continue;
        };
        any = true;
        if *voice == Voice::Blank {
            continue;
        }
        let place = usize::from(*voice == Voice::Sample);
        for (sum, sides) in sums.iter_mut().zip(f.rows.iter().zip(negative)) {
            for (side, row) in [sides.0, sides.1].into_iter().enumerate() {
                let Some((r, h)) = row.as_ref().and_then(|r| Some((r, r.hit.as_ref()?))) else {
                    continue;
                };
                sum[2 + place][side] += h.height;
                if r.detected() {
                    sum[place][side] += h.height;
                }
            }
        }
    }
    let one = |s: [[f64; 2]; 4]| {
        let of = s.into_iter().find(|v| *v != [0.0; 2]).unwrap_or_default();
        taller(of[0], of[1])
    };
    any.then(|| sums.into_iter().map(one).collect())
}

/// The choice of the log for each polarity taken: the targets that name none and were read in it.
pub(super) fn choices(targets: &[Target], taken: &[i8]) -> Vec<Choice> {
    let key = |p| if p > 0 { "polarity.+" } else { "polarity.-" };
    [1, -1]
        .into_iter()
        .filter_map(|p| {
            let ids: Vec<&str> = (targets.iter().zip(taken))
                .filter(|(t, side)| t.polarity.is_none() && **side == p)
                .map(|(t, _)| t.id.as_str())
                .collect();
            (!ids.is_empty()).then(|| Choice {
                key: key(p),
                value: ids.join(" "),
                reason: format!(
                    "the list names no polarity and files hold scans of both in turn: these targets have the larger peaks in {} over the standards, or over the samples when no standard holds them",
                    sign(p)
                ),
            })
        })
        .collect()
}
