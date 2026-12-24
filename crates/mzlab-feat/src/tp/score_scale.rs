//! The weights of the score of a product and how they add up: four sets by whether the parent has a structure and the row an MS2.

use super::Ranked;

/// Added to a share before its logarithm; a share that could not be measured counts as `UNKNOWN`.
const SHARE_FLOOR: f64 = 0.02;
const UNKNOWN: f64 = 0.02;
/// The shape quality at which the term is zero (about the median of the rows of the development series; a row whose quality was not measured sits here).
const SHAPE_REF: f64 = 0.9;
/// The weight of the shape quality: one step of 0.1 is half a point of score. Fitted on the development series on top of the other weights.
const SHAPE: f64 = 5.0;

/// The weights of the parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Scale {
    pub base: f64,
    /// One bond cut, two bonds cut, no piece within two cuts; without a structure `none` is the weight of another skeleton than the parent's.
    pub one: f64,
    pub two: f64,
    pub none: f64,
    /// Per oxygen, and per pair of hydrogens, away from the piece.
    pub d_o: f64,
    pub d_h: f64,
    pub ppm: f64,
    pub shared: f64,
    pub losses: f64,
    pub explained: f64,
    /// The M+1/M against the one of the formula. Zero today: it moved nothing on the series it was fitted on, and the M+1 of half the products is not
    /// measured at all (`evid::producers::m1_ratio`).
    pub m1: f64,
    /// The shape quality of the peak of the row (0 to 1): a peak that is not a peak is rarely a product.
    pub shape: f64,
}

/// The weights for a parent with (or without) a structure and with (or without) an MS2.
pub(super) fn scale(structure: bool, ms2: bool) -> Scale {
    let w = |base,
             [one, two, none]: [f64; 3],
             [d_o, d_h, ppm]: [f64; 3],
             [shared, losses, explained]: [f64; 3]| {
        Scale {
            base,
            one,
            two,
            none,
            d_o,
            d_h,
            ppm,
            shared,
            losses,
            explained,
            m1: 0.0,
            shape: SHAPE,
        }
    };
    match (structure, ms2) {
        (true, true) => w(
            0.95,
            [-0.8, -1.95, -4.35],
            [0.15, -0.5, -0.85],
            [0.65, 0.1, 4.1],
        ),
        (true, false) => w(
            0.1,
            [-1.05, -2.5, -5.55],
            [0.0, -0.6, -1.0],
            [0.0, 0.0, 0.0],
        ),
        (false, true) => w(1.9, [0.0, 0.0, -2.25], [0.0, 0.0, -1.0], [0.95, 0.2, 3.95]),
        (false, false) => w(-0.35, [0.0, 0.0, -2.95], [0.0, 0.0, -1.25], [0.0, 0.0, 0.0]),
    }
}

impl Scale {
    /// The score without the share the formula explains, which costs most to measure.
    pub(super) fn before(&self, k: &Ranked, ppm: f64) -> f64 {
        let log = |v: Option<f64>| libm::log(v.unwrap_or(UNKNOWN) + SHARE_FLOOR);
        let cut = match k.cuts {
            Some(0) => 0.0,
            Some(1) => self.one,
            Some(_) => self.two,
            None => self.none,
        };
        self.base
            + cut
            + self.d_o * f64::from(k.d_o.abs().min(6))
            + self.d_h * (f64::from(k.d_h.abs()) / 2.0).min(6.0)
            + self.ppm * ppm.abs().min(5.0)
            + self.shared * log(k.shared)
            + self.losses * log(k.losses)
            + self.shape * (k.shape.unwrap_or(SHAPE_REF) - SHAPE_REF)
            + self.m1 * k.m1.map_or(0.0, |r| libm::log(r.max(0.05)).abs().min(2.0))
    }

    pub(super) fn with_explained(&self, before: f64, explained: Option<f64>) -> f64 {
        before + explained.map_or(0.0, |v| self.explained * (v - 0.6))
    }
}
