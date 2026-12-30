//! Ranking with the local evidence of every treated trace: what keeps a row of pure background from being promoted, and the
//! measures kept for it.

use mzlab_core::peakq::local_evidence::{across_files, measure, Evidence, Support};

use super::{LocalTrace, Rank, TpBlock, ST_TP, ST_UNEXPLAINED};

impl TpBlock {
    /// Inspect every treatment file, even after finding a credible peak. Report
    /// missing measurements explicitly and never use controls as positive support.
    pub fn rank_with_traces<'a>(
        &mut self,
        inp: &Rank,
        treated: &[usize],
        mut trace: impl FnMut(usize, usize) -> Option<LocalTrace<'a>>,
        mut inspect: impl FnMut(usize, usize, Option<Evidence>),
    ) {
        let mut support = vec![Support::Uncertain; self.status.len()];
        let mut evidence = Vec::with_capacity(treated.len());
        let mut best = vec![None; self.status.len()];
        for (row, &status) in self.status.iter().enumerate() {
            if !matches!(status, ST_TP | ST_UNEXPLAINED) {
                continue;
            }
            evidence.clear();
            for &file in treated {
                let measured = if file < inp.aligned.n_files {
                    trace(row, file).and_then(|x| measure(x.time, x.signal, x.centre, x.radius))
                } else {
                    None
                };
                inspect(row, file, measured);
                evidence.push(measured);
            }
            support[row] = across_files(evidence.iter().copied());
            best[row] = evidence.iter().flatten().copied().reduce(Evidence::higher);
        }
        self.rank_with_support(inp, &support);
        self.record_background(&best);
    }
}
