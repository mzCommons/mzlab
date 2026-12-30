//! The trace of a target with its peaks, kept for the next target. The peak engine reads the whole trace whatever the RT window is, and a list made
//! from a compound's products holds many targets with one m/z, or with m/z so close that no point falls between them: their columns are the same
//! numbers, and the peaks are found once.

use mzlab_core::json::round;
use mzlab_core::peakq_lrauto::LrAuto;
use mzlab_core::rawxic::{peaks_of, tallest_of, Hit};
use mzlab_core::smallint::rounded;

use super::params::Params;

/// A column of the sweep, rounded like `trace xic`, and every peak of it.
pub(super) struct Trace {
    raw: (Vec<f64>, Vec<f64>),
    pub rt: Vec<f64>,
    pub y: Vec<f64>,
    peaks: LrAuto,
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

impl Trace {
    fn new(rt: &[f64], y: &[f64], p: &Params) -> Trace {
        let raw = (rt.to_vec(), y.to_vec());
        let rt: Vec<f64> = rt.iter().map(|&x| round(x, 4)).collect();
        let y = rounded(y);
        Trace {
            peaks: peaks_of(&rt, &y, p.smooth_half, p.valley_pct),
            raw,
            rt,
            y,
        }
    }

    /// The trace of a column: reuses `last` when both axes match bit-for-bit, and reuses the rounded `rt` axis when only `y` differs.
    pub fn of<'a>(last: &'a mut Option<Trace>, rt: &[f64], y: &[f64], p: &Params) -> &'a Trace {
        let trace = match last.take() {
            Some(t) if same(&t.raw.0, rt) => {
                if same(&t.raw.1, y) {
                    t
                } else {
                    let y_raw = y.to_vec();
                    let y_rnd = rounded(y);
                    Trace {
                        peaks: peaks_of(&t.rt, &y_rnd, p.smooth_half, p.valley_pct),
                        raw: (t.raw.0, y_raw),
                        rt: t.rt,
                        y: y_rnd,
                    }
                }
            }
            _ => Trace::new(rt, y, p),
        };
        last.insert(trace)
    }

    /// `rawxic::tallest` of the window.
    pub fn tallest(&self, (a, b): (f64, f64)) -> (Option<Hit>, usize, usize, bool) {
        tallest_of(&self.peaks, &self.rt, &self.y, a, b)
    }
}
