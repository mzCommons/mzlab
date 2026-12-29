//! The four shapes a product can follow over the treatment time, fitted with `bank::Bank`: formation `1 - exp(-k t)`, rise and fall
//! (Bateman A -> B -> C), flat and decay `exp(-k t)`. The shape is chosen by `AICc`; the report is the shape and the gap to the second best.

use super::bank::{aicc, grid, grid_for, known, Bank, Hit, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Formation = 0,
    Bateman = 1,
    Flat = 2,
    Decreasing = 3,
}

impl Form {
    pub const ALL: [Form; 4] = [Form::Formation, Form::Bateman, Form::Flat, Form::Decreasing];

    pub fn name(self) -> &'static str {
        ["formation", "rise_fall", "flat", "decay"][self as usize]
    }

    fn n_rates(self) -> usize {
        [1, 2, 0, 1][self as usize]
    }
}

/// One fitted shape: rate constants (1/min), scale in the square-root space of `y / ymax`, `AICc`.
#[derive(Clone, Copy, Debug)]
pub struct FormFit {
    pub form: Form,
    pub rates: [f64; 2],
    pub scale: f64,
    pub ymax: f64,
    pub sse: f64,
    pub aicc: f64,
}

/// Concentration of the intermediate B of A -> B -> C (parent 1, rates `k1`, `k2`) at time `t`; the limit `k1 t exp(-k1 t)` when the rates are equal.
pub fn bateman(k1: f64, k2: f64, t: f64) -> f64 {
    let d = k2 - k1;
    if d == 0.0 {
        k1 * t * libm::exp(-k1 * t)
    } else {
        k1 * libm::exp(-k1 * t) * (-libm::expm1(-d * t)) / d
    }
}

/// Groups of curves in the bank: the four shapes, `NO_FALL` and `ADDED_BELL`.
const GROUPS: usize = 6;
/// Group of the two-rate curves of `grid()` that do not fall in the series (`falls`): `generation` compares them, the shape `Bateman` does not have them.
const NO_FALL: u8 = 4;
/// Group of the rise-and-fall curves of the continued grid (`grid_for`): candidates for the shape `Bateman`, unknown to `generation`, which keeps `grid()`.
const ADDED_BELL: u8 = 5;
/// Level of the last time against the peak at which a two-rate curve is a rise and fall. Synthetic series with 5 and 10 % noise: a higher level calls more
/// formations a rise and fall, a lower one loses the bells that fall by a quarter.
const FALLEN: f64 = 0.85;

/// Whether the two-rate curve falls in the series: the last time is after the peak and at `FALLEN` of it or less. The others only rise or stay on a plateau,
/// and with one rate more they follow the noise of a formation better than the curve of a formation does.
fn falls(k1: f64, k2: f64, last: f64) -> bool {
    let peak = if k1 == k2 {
        1.0 / k1
    } else {
        libm::log(k2 / k1) / (k2 - k1)
    };
    peak < last && bateman(k1, k2, last) <= FALLEN * bateman(k1, k2, peak)
}

/// The better of two hits (the first on ties).
fn better(a: Option<Hit>, b: Option<Hit>) -> Option<Hit> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.sse < a.sse { b } else { a }),
        (a, b) => a.or(b),
    }
}

fn curve(r: &Row, t: f64) -> f64 {
    match r.group {
        0 => -libm::expm1(-r.p[0] * t),
        1 | NO_FALL | ADDED_BELL => bateman(r.p[0], r.p[1], t),
        2 => 1.0,
        _ => libm::exp(-r.p[0] * t),
    }
}

/// Model curves of the four shapes on a fixed vector of times; a fit can use any subset of the columns (leave one out, bootstrap).
pub struct FormBank {
    bank: Bank,
}

impl FormBank {
    pub fn new(times: &[f64]) -> FormBank {
        let (g, base) = (grid_for(times), grid());
        let last = times.iter().copied().fold(0.0, f64::max);
        let mut rows = Vec::with_capacity(g.len() * (g.len() + 1) / 2 + 2 * g.len() + 1);
        let row = |group: u8, a: f64, b: f64| Row {
            group,
            p: [a, b, 0.0],
        };
        rows.extend(g.iter().map(|&k| row(0, k, 0.0)));
        for (i, &a) in g.iter().enumerate() {
            // the shape is symmetric in its two rates: ascending pairs
            for &b in &g[i..] {
                let known = a >= base[0] && b <= base[base.len() - 1];
                match (known, falls(a, b, last)) {
                    (true, true) => rows.push(row(1, a, b)),
                    (true, false) => rows.push(row(NO_FALL, a, b)),
                    (false, true) => rows.push(row(ADDED_BELL, a, b)),
                    (false, false) => {}
                }
            }
        }
        rows.push(row(2, 0.0, 0.0));
        rows.extend(g.iter().map(|&k| row(3, k, 0.0)));
        let t = times.to_vec();
        FormBank {
            bank: Bank::new(rows, t.len(), |r, j| curve(r, t[j])),
        }
    }

    pub fn n_times(&self) -> usize {
        self.bank.n_times()
    }

    /// Best fit of every shape on the columns `cols` of `y`, ordered by `AICc` (ties keep the order of `Form::ALL`). Empty under 3 points.
    pub fn fit_cols(&self, y: &[f64], cols: &[usize]) -> Vec<FormFit> {
        let mut out: Vec<_> = self.candidates(y, cols).collect();
        crate::sortc::any_by(&mut out, |a, b| a.aicc.total_cmp(&b.aicc));
        out
    }

    fn candidates(&self, y: &[f64], cols: &[usize]) -> impl Iterator<Item = FormFit> + '_ {
        let n = cols.len();
        let (hits, ymax) = if n < 3 {
            (vec![None; GROUPS], 0.0)
        } else {
            let (yt, ymax) = Bank::normalise(y, cols);
            let mut hits = self.bank.fit_groups(cols, &yt, GROUPS);
            hits[1] = better(hits[1], hits[ADDED_BELL as usize]);
            (hits, ymax)
        };
        Form::ALL
            .into_iter()
            .filter_map(move |f| hits[f as usize].map(|h| self.make(f, h, ymax, n)))
    }

    /// Keep the first minimum in Form::ALL order, just like the stable full ranking.
    pub(super) fn winner(&self, y: &[f64], cols: &[usize]) -> Option<Form> {
        self.candidates(y, cols)
            .min_by(|a, b| a.aicc.total_cmp(&b.aicc))
            .map(|fit| fit.form)
    }

    fn make(&self, form: Form, h: Hit, ymax: f64, n: usize) -> FormFit {
        let p = self.bank.rows[h.row].p;
        FormFit {
            form,
            rates: [p[0], p[1]],
            scale: h.scale,
            ymax,
            sse: h.sse,
            aicc: aicc(h.sse, n, form.n_rates() + 1),
        }
    }

    /// The best `AICc` of the two-rate curves of `grid()`, those that do not fall included (the first-generation model of `generation`) and its rates.
    pub fn best_bateman(&self, y: &[f64]) -> Option<FormFit> {
        let cols = known(y);
        if cols.len() < 3 {
            return None;
        }
        let (yt, ymax) = Bank::normalise(y, &cols);
        let hits = self.bank.fit_groups(&cols, &yt, GROUPS);
        let hit = better(hits[1], hits[NO_FALL as usize])?;
        Some(self.make(Form::Bateman, hit, ymax, cols.len()))
    }

    /// All the shapes on all the known points.
    pub fn fit(&self, y: &[f64]) -> Vec<FormFit> {
        self.fit_cols(y, &known(y))
    }
}

/// Fits the four shapes to `y` at `times` (builds a bank: reuse a `FormBank` for many profiles on the same times).
pub fn fit_forms(times: &[f64], y: &[f64]) -> Vec<FormFit> {
    if times.len() != y.len() {
        return Vec::new();
    }
    FormBank::new(times).fit(y)
}

/// Shape chosen and the `AICc` gap to the second best (`f64::INFINITY` when there is only one).
pub fn choice(fits: &[FormFit]) -> Option<(Form, f64)> {
    let best = fits.first()?;
    Some((
        best.form,
        fits.get(1).map_or(f64::INFINITY, |s| s.aicc - best.aicc),
    ))
}
