//! The fixed-step cue of the spectrum type: a quadrupole or ion trap scan saved with its zeros left out keeps the points of one grid (every gap a whole
//! number of steps) and many of them are still neighbours, one step apart. A centroid list has no common step: this is asked before the density of the
//! points, so a profile with most of its zeros missing is not taken for ion counts.
use super::{FINE_STEP, MAX_STEP};

/// Gaps compared with the step: longer ones add the rounding of the step up.
const NEAR_STEPS: f64 = 20.0;
/// A gap is a whole number of steps within this share of a step.
const STEP_TOL: f64 = 0.1;
/// Share of the near gaps that must be whole numbers of steps (chance gives about 0.2).
pub const GRID_SHARE: f64 = 0.95;
/// Share of all the gaps that are one step: neighbours of the grid. Zero-suppressed scans of triple quads and traps start at 0.11.
pub const NEIGHBOUR_SHARE: f64 = 0.1;
/// Gaps of one step a level needs at least (as the points of `SHORT_MIN_POINTS`).
pub const NEIGHBOUR_MIN: usize = 9;
/// Gaps kept per level: enough to judge a grid, and a dense file does not grow the memory.
const KEPT: usize = 1 << 15;

/// The neighbour spacings of the scans of one MS level that may be steps of a grid.
#[derive(Clone, Default)]
pub(super) struct Grid {
    near: Vec<f64>,
    gaps: usize,
}

impl Grid {
    /// One more spacing, above zero. The ones under `FINE_STEP` have their own rule and only count.
    pub fn add(&mut self, gap: f64) {
        if self.near.len() == KEPT {
            return;
        }
        self.gaps += 1;
        if (FINE_STEP..=NEAR_STEPS * MAX_STEP).contains(&gap) {
            self.near.push(gap);
        }
    }

    /// The share of the spacings that are one step of the grid they are all on; `None` when there is no grid.
    pub fn neighbours(&self) -> Option<f64> {
        let step = self.near.iter().copied().fold(f64::INFINITY, f64::min);
        if step > MAX_STEP {
            return None;
        }
        let steps = || {
            self.near
                .iter()
                .map(|g| g / step)
                .filter(|n| *n <= NEAR_STEPS)
        };
        let near = steps().count();
        let on = steps()
            .filter(|n| (n - n.round()).abs() <= STEP_TOL)
            .count();
        let one = steps().filter(|n| *n <= 1.0 + STEP_TOL).count();
        (one >= NEIGHBOUR_MIN && on as f64 >= GRID_SHARE * near as f64)
            .then(|| one as f64 / self.gaps as f64)
    }

    /// The points are a profile on a fixed step, however many zeros are missing.
    pub fn is_profile(&self) -> bool {
        self.neighbours().is_some_and(|s| s >= NEIGHBOUR_SHARE)
    }
}
