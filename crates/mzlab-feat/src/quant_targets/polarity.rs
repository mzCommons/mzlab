//! Files with polarity switching in `quant.targets`. A target that names no polarity is read in the scans of each (`mzlab_core::polturn`: a trace of both is
//! cut at every scan of the other), then the whole run keeps one for it, the one with the larger peaks over the files, so its areas compare file by file.

use mzlab_core::polturn::{sign, taller};

use super::run::{Choice, Row};
use super::targets::Target;

/// The rows of one file in the order of the targets, and the negative ones of the targets read in both polarities.
pub(crate) struct Sides {
    rows: Vec<Option<Row>>,
    negative: Option<Vec<Option<Row>>>,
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

/// The polarity of every target (used for those that name none), or `None` when no file was read in both.
pub(super) fn choose<'a>(
    targets: &[Target],
    blank: &[bool],
    files: impl Iterator<Item = &'a Sides>,
) -> Option<Vec<i8>> {
    // the heights of the detected peaks over the files, and those of any peak for a target never detected
    let mut sums = vec![[[0.0f64; 2]; 2]; targets.len()];
    let mut any = false;
    for (f, blank) in files.zip(blank) {
        let Some(negative) = &f.negative else {
            continue;
        };
        any = true;
        if *blank {
            continue;
        }
        for (sum, sides) in sums.iter_mut().zip(f.rows.iter().zip(negative)) {
            for (side, row) in [sides.0, sides.1].into_iter().enumerate() {
                let Some((r, h)) = row.as_ref().and_then(|r| Some((r, r.hit.as_ref()?))) else {
                    continue;
                };
                sum[1][side] += h.height;
                if r.detected() {
                    sum[0][side] += h.height;
                }
            }
        }
    }
    let one = |[seen, all]: [[f64; 2]; 2]| {
        let of = if seen == [0.0; 2] { all } else { seen };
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
                    "the list names no polarity and files hold scans of both in turn: these targets have the larger peaks in {} over the files",
                    sign(p)
                ),
            })
        })
        .collect()
}
