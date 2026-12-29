//! What a run of `quant.targets` made, and the forms it is read in.

use mzlab_core::ion_judge::Judged;

use super::rtref::Hint;
use super::run::Row;
use super::targets::Target;
use super::text;

/// What a run made: the long table (CSV), the log (`quant-targets-log/1`) and the warning keys; `json` writes the same rows as
/// `quant-targets/1` from the rows themselves.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub csv: String,
    pub log: String,
    pub warnings: Vec<String>,
    pub hints: Vec<Hint>,
    pub(super) rows: Vec<Row>,
    pub(super) names: Vec<String>,
    pub(super) targets: Vec<Target>,
    pub(super) rt_on: bool,
    pub(super) ions_on: bool,
    /// The quantifier of each target and the judgement of each row (a list with ions of a compound).
    pub(super) pairs: Vec<Option<usize>>,
    pub(super) ratios: Option<Vec<Judged>>,
}

impl Outcome {
    /// The rows and the log as `quant-targets/1`.
    pub fn json(&self) -> String {
        text::json(
            &self.rows,
            &self.names,
            &self.targets,
            &self.log,
            self.rt_on,
            self.ions_on,
            self.ratios.as_deref().map(|r| (r, &*self.pairs)),
        )
    }

    /// The ion ratio of every qualifier in every file, in file then target order; empty when the list has no ions of a compound.
    pub fn ion_ratios(&self) -> Vec<IonRatio<'_>> {
        let judged = self.ratios.as_deref().unwrap_or_default();
        (self.rows.iter().zip(judged))
            .filter_map(|(r, j)| {
                Some(IonRatio {
                    file: r.file,
                    qualifier: &self.targets[r.target],
                    quantifier: &self.targets[self.pairs[r.target]?],
                    judged: *j,
                })
            })
            .collect()
    }
}

/// The ratio of one qualifier in one file (its place in the run).
pub struct IonRatio<'a> {
    pub file: usize,
    pub qualifier: &'a Target,
    pub quantifier: &'a Target,
    pub judged: Judged,
}
