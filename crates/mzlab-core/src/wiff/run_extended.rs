//! The spectra and chromatograms of a sample (a TIC for each full scan or MRM experiment) for the readers module (feature `estesi`): as `run.rs` (SIM experiments as in `run.rs`), and the MRM blocks may be scheduled (sMRM: a transition
//! is a point of its chromatogram only in the scans where it was acquired) and the experiments of a sample may be several (one TIC each). A row of size 0
//! (a cycle that acquired nothing) is left out, so that the TIC and every transition of a dense experiment keep the same times.

use super::super::chromatograms::Blocks;
use super::super::{scan, Record, Wiff};
use super::block_count;
use crate::error::Result;
use crate::idxread::ReadAt;
use crate::mzml::{Chromatogram, Spectrum};

impl Wiff {
    /// Gives the spectra one at a time to `on` (profile; the empty scans are left out) and returns the chromatograms of the MRM blocks.
    pub fn visit<R: ReadAt>(
        &self,
        scan: &mut R,
        on: &mut dyn FnMut(Spectrum) -> Result<()>,
    ) -> Result<Vec<Chromatogram>> {
        let mut blocks = Blocks::new(self.experiments.len().max(1));
        let (mut n, mut tally) = (0, scan::Tally::default());
        for r in self.records.iter().filter(|r| !r.cut(self.scan_len)) {
            let block = scan::read_block(scan, self.scan_len, r, Some(&mut tally))?;
            if let scan::Block::Scan(p) = block {
                if p.mz.is_empty() {
                    if self.whole_rows(r.experiment) {
                        blocks.add_empty(self.slot(r.experiment), r);
                    }
                    continue;
                }
                if self.has_tic(r.experiment) {
                    blocks.add_tic(
                        self.slot(r.experiment),
                        r,
                        p.intensity.iter().copied().reduce(f64::max),
                    );
                }
                on(self.spectrum_of(n, r, p))?;
                n += 1;
            } else if r.tof.is_some() {
                if r.size == 0 {
                    blocks.add_empty(self.slot(r.experiment), r);
                }
            } else if !matches!(block, scan::Block::Damaged)
                && r.size > 0
                && !self.scan_experiment(r.experiment)
                && let Some(c) =
                    blocks.take(scan::mrm_cols(scan, self.scan_len, r.at, r.size as usize)?)
            {
                blocks.add(r, c);
            }
        }
        tally.check()?;
        Ok(self.chromatograms_of(blocks))
    }

    /// The chromatograms of the MRM blocks only (no scan is decoded), and the MRM cycles read and left out. `counts`: the point count of each record's
    /// head when the reader already read them.
    pub fn chromatograms<R: ReadAt>(
        &self,
        scan: &mut R,
        counts: Option<&[Option<u32>]>,
    ) -> Result<(Vec<Chromatogram>, super::super::chromatograms::Cycles)> {
        let mut blocks = Blocks::new(self.experiments.len().max(1));
        for (i, r) in self
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.cut(self.scan_len))
        {
            let count = match counts.and_then(|c| c.get(i)) {
                Some(&c) => c,
                None => block_count(scan, self.scan_len, r)?,
            };
            if r.tof.is_some() {
                // a TOF block that cannot be counted is damaged and left out; one of size 0 is a cycle with no ion
                match (count, r.size) {
                    (Some(c), _) if c > 0 => blocks.add_tic(self.slot(r.experiment), r, None),
                    (_, 0) => blocks.add_empty(self.slot(r.experiment), r),
                    _ => {}
                }
                continue;
            }
            if let Some(count) = count {
                if count > 0 && self.has_tic(r.experiment) {
                    blocks.add_tic(self.slot(r.experiment), r, None);
                } else if count == 0 && self.whole_rows(r.experiment) {
                    blocks.add_empty(self.slot(r.experiment), r);
                }
                continue;
            }
            if r.size == 0 || self.scan_experiment(r.experiment) {
                continue;
            }
            if let Some(c) =
                blocks.take(scan::mrm_cols(scan, self.scan_len, r.at, r.size as usize)?)
            {
                blocks.add(r, c);
            }
        }
        let cycles = blocks.cycles;
        Ok((self.chromatograms_of(blocks), cycles))
    }
}

impl Blocks {
    fn add(&mut self, r: &Record, c: scan::Cols) {
        let Some(e) = self.experiments.get_mut(r.experiment) else {
            return;
        };
        e.time.push(r.time_min);
        e.tic.push(r.tic);
        if e.cols.len() < c.width {
            e.cols.resize_with(c.width, Default::default);
        }
        let mut top = f64::NEG_INFINITY;
        for (j, x) in c.points {
            top = top.max(x);
            if let Some(col) = e.cols.get_mut(j) {
                col.0.push(r.time_min);
                col.1.push(x);
            }
        }
        e.bpc.push(if top.is_finite() { top } else { 0.0 });
    }
}
