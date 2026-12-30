//! The sample against the blank: the means of a row, its ratios and the peaks they are read from.

use mzlab_core::json::Out;

use super::Views;
use crate::aligned::{no_peak, Aligned, CELL_FILLED};
use crate::filters_blank::{blank_level, covers, BlankOpts};

/// The area of a peak the detection found: nothing for a filled or an empty cell.
pub(super) fn found_area(t: &Aligned, r: usize, f: usize) -> Option<f64> {
    let c = t.cell(r, f);
    (!no_peak(t.state[c]) && t.state[c] != CELL_FILLED).then(|| t.area[c])
}

fn mean_area(t: &Aligned, r: usize, files: &[usize]) -> Option<f64> {
    let v: Vec<f64> = files.iter().filter_map(|&f| found_area(t, r, f)).collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

impl Views<'_> {
    /// The mean of a row over some files as the blank filter takes it: a file without a peak counts as 0. `None` when no file measured the row.
    pub(super) fn mean_level(&self, r: usize, files: &[usize]) -> Option<f64> {
        if !files.iter().any(|&f| covers(self.t, r, f)) {
            return None;
        }
        let opts = BlankOpts {
            detected_only: true,
            ..BlankOpts::default()
        };
        // no factor is read in area, so this cannot fail
        blank_level(self.t, None, &opts, r, files).ok()
    }

    /// The numbers of a row against the blank. `blank_ratio` is mean blank over mean sample; `sample_to_blank` is the number a reader sees: the largest sample over the blank.
    pub(super) fn against_blank(&self, o: &mut Out, r: usize) {
        let t = self.t;
        let br = match (mean_area(t, r, &self.blanks), mean_area(t, r, &self.real)) {
            (Some(b), Some(s)) if s > 0.0 => Some(b / s),
            _ => None,
        };
        let blank = self.mean_level(r, &self.blanks);
        let found = self.real.iter().filter_map(|&f| found_area(t, r, f));
        let top = found.reduce(f64::max);
        let sb = blank.filter(|&b| b > 0.0).and_then(|b| Some(top? / b));
        // the highest sample as the reader sees it: 0 when the samples were measured and none shows the signal
        let measured = self.real.iter().any(|&f| covers(t, r, f));
        o.raw(",\"blank_ratio\":")
            .opt(br)
            .raw(",\"sample_mean\":")
            .opt(self.mean_level(r, &self.real))
            .raw(",\"sample_max\":")
            .opt(measured.then(|| top.unwrap_or(0.0)))
            .raw(",\"blank_mean\":")
            .opt(blank)
            .raw(",\"sample_to_blank\":")
            .opt(sb);
    }
}
