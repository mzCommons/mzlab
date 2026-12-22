//! "Constant across the files": what stands in for the blank fold when the series has no blank. A background ion has the same area in every sample, while the
//! samples differ from one another. The rule is not judged on a series whose rows are all constant (replicates of one sample): there it says nothing.

use crate::aligned::Aligned;
use crate::norm::measured;
use crate::sortc::SortC;

/// Files the row must be measured in, all of them samples.
pub const MIN_FILES: usize = 4;
/// Largest coefficient of variation of a constant row, percent.
pub const MAX_CV: f64 = 20.0;
/// The series varies when the median CV of its complete rows is at least this, percent, over at least `MIN_ROWS` rows.
pub const MIN_SERIES_CV: f64 = 40.0;
pub const MIN_ROWS: usize = 10;

/// CV (percent, n - 1) of the areas of `row` over `files`; `None` when a file has no area.
fn cv(t: &Aligned, row: usize, files: &[usize]) -> Option<f64> {
    let v: Option<Vec<f64>> = files.iter().map(|&k| measured(t, row, k)).collect();
    let v = v?;
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let ss: f64 = v.iter().map(|x| (x - mean) * (x - mean)).sum();
    Some(100.0 * libm::sqrt(ss / (n - 1.0)) / mean)
}

/// The sample files of a series that varies.
pub struct Constant {
    files: Vec<usize>,
}

impl Constant {
    /// `None` when the series cannot tell: too few files, too few complete rows, or rows that hardly vary.
    pub fn new(t: &Aligned, files: Vec<usize>) -> Option<Constant> {
        if files.len() < MIN_FILES {
            return None;
        }
        let mut all: Vec<f64> = (0..t.len()).filter_map(|r| cv(t, r, &files)).collect();
        all.sortc_by(f64::total_cmp);
        let varies = all.len() >= MIN_ROWS && all[all.len() / 2] >= MIN_SERIES_CV;
        varies.then_some(Constant { files })
    }

    /// `(CV percent, files)` when the row is constant.
    pub fn of(&self, t: &Aligned, row: usize) -> Option<(f64, usize)> {
        cv(t, row, &self.files)
            .filter(|&x| x <= MAX_CV)
            .map(|x| (x, self.files.len()))
    }
}
