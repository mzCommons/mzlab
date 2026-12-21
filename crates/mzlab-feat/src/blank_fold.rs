//! The blank rule of one table row: its best sample area over the mean area of the blank files (the quantities of the blank filter). `background` reads it
//! row by row; the roles of the files come from a `samples/1` document.

use crate::aligned::Aligned;
use crate::filters_blank::{blank_level, BlankOpts};
use crate::norm::measured;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

/// The columns of the blank files and of the sample files of `samples` (`samples/1`, one entry per file of the table, matched by position).
pub fn roles(samples: &[u8], n_files: usize) -> Result<(Vec<usize>, Vec<usize>)> {
    let bad = || Error::new("error.badSamples");
    let doc = parse(samples).map_err(|_| bad())?;
    if doc.get("schema").and_then(Value::str) != Some("samples/1") {
        return Err(bad());
    }
    let kinds: Vec<&str> = doc
        .get("samples")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|c| c.get("kind").and_then(Value::str).unwrap_or(""))
        .collect();
    if kinds.len() != n_files {
        return Err(bad());
    }
    let of = |kind: &str| (0..kinds.len()).filter(|&k| kinds[k] == kind).collect();
    Ok((of("blank"), of("sample")))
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
