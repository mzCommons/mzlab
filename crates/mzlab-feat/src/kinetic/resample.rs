//! Stability of the chosen shape under resampling: leave one point out (no replicates) or bootstrap (replicates). The proof counts only if the
//! same shape wins in at least 80 % of the fits. The random generator is `SplitMix64`: the same seed gives the same bytes everywhere.

use super::bank::known;
use super::forms::{Form, FormBank};
pub use mzlab_core::rng::SplitMix64;

#[derive(Clone, Copy, Debug)]
pub enum Resample {
    LeaveOneOut,
    Bootstrap { draws: u32, seed: u64 },
}

/// Shape of the full fit and how often the resampled fits agree with it.
#[derive(Clone, Copy, Debug)]
pub struct Stability {
    pub best: Form,
    pub n: u32,
    pub same: u32,
    pub counts: [u32; 4],
}

impl Stability {
    pub fn share(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.same as f64 / self.n as f64
        }
    }

    pub fn stable(&self) -> bool {
        self.n > 0 && self.same as f64 >= 0.8 * self.n as f64
    }
}

impl FormBank {
    /// Shape of the full fit and of the resampled ones. `None` under 4 points (a point left out would leave fewer than 3).
    pub fn stability(&self, y: &[f64], mode: Resample) -> Option<Stability> {
        let all = known(y);
        let m = all.len();
        if m < 4 || y.len() != self.n_times() {
            return None;
        }
        let best = self.winner(y, &all)?;
        let mut st = Stability {
            best,
            n: 0,
            same: 0,
            counts: [0; 4],
        };
        let mut rng = SplitMix64(match mode {
            Resample::Bootstrap { seed, .. } => seed,
            Resample::LeaveOneOut => 0,
        });
        let runs = match mode {
            Resample::LeaveOneOut => m as u32,
            Resample::Bootstrap { draws, .. } => draws,
        };
        let mut cols = Vec::with_capacity(m);
        for r in 0..runs as usize {
            cols.clear();
            match mode {
                Resample::LeaveOneOut => {
                    cols.extend_from_slice(&all[..r]);
                    cols.extend_from_slice(&all[r + 1..]);
                }
                Resample::Bootstrap { .. } => {
                    cols.extend((0..m).map(|_| all[(rng.next() % m as u64) as usize]))
                }
            }
            if let Some(f) = self.winner(y, &cols) {
                st.n += 1;
                st.counts[f as usize] += 1;
                st.same += (f == best) as u32;
            }
        }
        Some(st)
    }
}
