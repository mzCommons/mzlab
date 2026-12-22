//! The blank rule of one table row: its best sample area over the mean area of the blank files (the quantities of the blank filter). `background` reads it
//! row by row; the roles of the files come from a `samples/1` document.

use crate::aligned::Aligned;
use crate::filters_blank::{blank_level, BlankOpts};
use crate::norm::measured;
use crate::samples::{by_name_only, columns, samples_of};
use mzlab_core::error::{Error, Result};

/// The blank columns, the sample columns and the number of columns the samples do not know. A column takes its role from the file it holds (its SHA-256, else its
/// name, as everywhere in the statistics), never from its position: the order of the files in `samples/1` does not change the verdict. `inputs` are the
/// `(name, SHA-256)` of the table columns; a document that knows none of them, or gives one the SHA-256 of another, is `error.badSamples`.
pub fn roles(
    samples: &[u8],
    inputs: &[(String, String)],
) -> Result<(Vec<usize>, Vec<usize>, usize)> {
    let bad = || Error::new("error.badSamples");
    let all = samples_of(samples).map_err(|_| bad())?;
    let cols = columns(inputs, &all)?;
    let unknown = cols.iter().filter(|c| c.kind == "other").count();
    if inputs.is_empty() || unknown == cols.len() {
        return Err(bad());
    }
    let of = |kind: &str| (0..cols.len()).filter(|&k| cols[k].kind == kind).collect();
    // a file at time zero is a sample too: the parent compound is strongest there
    let sample = (0..cols.len())
        .filter(|&k| matches!(cols[k].kind.as_str(), "sample" | "t0"))
        .collect();
    Ok((of("blank"), sample, unknown))
}

/// How many columns took their role by name although the samples give another SHA-256: a converted copy, or a file that was replaced.
pub fn by_name(samples: &[u8], inputs: &[(String, String)]) -> Result<usize> {
    let cols = columns(inputs, &samples_of(samples)?)?;
    let pairs = cols.iter().zip(inputs);
    Ok(pairs
        .filter(|(c, (name, sha))| {
            c.kind != "other" && by_name_only((name, sha), (&c.file, &c.sha256))
        })
        .count())
}

/// The blank and sample columns of a table that has blank files.
pub struct BlankCheck {
    blank: Vec<usize>,
    sample: Vec<usize>,
}

impl BlankCheck {
    pub fn new(blank: Vec<usize>, sample: Vec<usize>) -> BlankCheck {
        BlankCheck { blank, sample }
    }

    /// `(fold, blank level)` of `row`: the best sample area over the blank level; `None` when the row is not in the blanks (level 0), which says nothing.
    pub fn fold(&self, t: &Aligned, row: usize) -> Option<(f64, f64)> {
        let level = blank_level(t, None, &BlankOpts::default(), row, &self.blank).unwrap_or(0.0);
        if level <= 0.0 {
            return None;
        }
        let best = self
            .sample
            .iter()
            .filter_map(|&k| measured(t, row, k))
            .fold(0.0, f64::max);
        Some((best / level, level))
    }
}
