//! How far `tp.link` is, in hundredths, from the file it is reading: the stored peaks are read once per file by the search of the hypotheses, the indexes
//! are opened once per file by the measures of the rows and once by the interpretation. The parts follow the times measured on a DDA series of 13 files in
//! the browser. It only listens: the bytes of the step are the same with or without it.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_feat::slabs::Stored;

/// The whole step.
pub const WHOLE: usize = 100;

/// The part of the step that reads the files.
#[derive(Clone, Copy)]
pub enum Part {
    Hypotheses,
    Rows,
    Interpretation,
}

/// Hundredths done when `part` starts file `k` of `n`. After its last file `Rows` still ranks the products: the gap before `Interpretation`.
pub fn at(part: Part, k: usize, n: usize) -> usize {
    let (from, to) = match part {
        Part::Hypotheses => (0, 42),
        Part::Rows => (42, 66),
        Part::Interpretation => (89, WHOLE),
    };
    from + (to - from) * k.min(n) / n.max(1)
}

/// Stored peaks that say which file is read.
pub struct Told<'a> {
    pub peaks: &'a mut dyn Stored,
    pub tell: &'a dyn Fn(usize),
}

impl Stored for Told<'_> {
    fn count(&self) -> usize {
        self.peaks.count()
    }
    fn bytes(&mut self, k: usize) -> Result<Vec<u8>> {
        (self.tell)(k);
        self.peaks.bytes(k)
    }
    fn weak(&mut self, k: usize) -> Result<Option<Vec<u8>>> {
        self.peaks.weak(k)
    }
    fn part(&mut self, k: usize) -> Result<Option<(Box<dyn ReadAt + '_>, u64)>> {
        self.peaks.part(k)
    }
    fn shift(&self, k: usize) -> f64 {
        self.peaks.shift(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_follow_one_another() {
        let all: Vec<usize> = [Part::Hypotheses, Part::Rows, Part::Interpretation]
            .into_iter()
            .flat_map(|p| (0..13).map(move |k| at(p, k, 13)))
            .collect();
        assert_eq!(all[0], 0);
        assert!(all.windows(2).all(|w| w[0] <= w[1]) && all[38] < WHOLE);
        assert_eq!(at(Part::Rows, 0, 0), 42);
    }
}
