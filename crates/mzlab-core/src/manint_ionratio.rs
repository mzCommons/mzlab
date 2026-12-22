//! The `ionratio` columns of `manint::table_text`: for each qualifier window, its area over the area of the quantifier window of the same file and
//! precursor, the median of that ratio in the standards, the historic band of Commission Decision 2002/657/EC (not the +-40 % of Regulation (EU) 2021/808) and the verdict. The quantifier of a
//! precursor is the channel named `quant...`, else the one with the lowest Q3, among the channels of the same compound (`compound.rs`). A pass over the whole table, since the reference needs the standards.

use super::{key_of, Channel, Row, Sample};
use crate::json::round;

/// The header cells of the group.
pub const IONRATIO_HEAD: &str = ",ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40";
/// How far apart (min) the apexes of a qualifier and its quantifier may be for the two windows to be one peak.
const APEX_TOL: f64 = 0.25;

/// The +-40 % relative deviation of Regulation (EU) 2021/808, Annex I, point 1.2.4.1, against the ratio of the standards. One band for every intensity; it alone does not show compliance.
pub const TOL_2021_808: f64 = 0.40;

/// Relative tolerance of a qualifier ratio by relative ion intensity (qualifier over the most intense ion): above 50 % +-20 %, above 20-50 % +-25 %,
/// above 10-20 % +-30 %, 10 % or less +-50 %.
pub fn eu_tol(relative: f64) -> f64 {
    match relative {
        r if r > 0.5 => 0.20,
        r if r > 0.2 => 0.25,
        r if r > 0.1 => 0.30,
        _ => 0.50,
    }
}

/// What a row says of its ion ratio: none of it for a quantifier, for a channel alone at its precursor or for a qualifier with no quantifier peak.
#[derive(Clone, Copy, Default)]
pub(super) struct Ion {
    ratio: Option<f64>,
    reference: Option<f64>,
    tol: Option<f64>,
    pass: Option<bool>,
    pass40: Option<bool>,
}

impl Ion {
    /// The five cells with the leading commas.
    pub(super) fn cells(&self) -> String {
        let n = |v: Option<f64>, d: usize| v.map_or(String::new(), |x| format!("{}", round(x, d)));
        let w = match self.pass {
            Some(true) => "pass",
            Some(false) => "fail",
            None => "",
        };
        let w40 = match self.pass40 {
            Some(true) => "pass",
            Some(false) => "fail",
            None => "",
        };
        format!(
            ",{},{},{},{w},{w40}",
            n(self.ratio, 4),
            n(self.reference, 4),
            n(self.tol, 2)
        )
    }
}

fn median(v: &mut [f64]) -> Option<f64> {
    crate::sortc::by(v, |a, b| a.total_cmp(b));
    let n = v.len();
    (n > 0).then(|| {
        if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        }
    })
}

/// Whether two channels are transitions of one compound: the same Q1 (0.01), names that do not say two compounds and no opposite polarity.
fn together(keys: &[Channel], pol: &[i8], a: usize, b: usize) -> bool {
    keys[a].0 .0 == keys[b].0 .0
        && pol[a] * pol[b] >= 0
        && super::same_compound(&keys[a].2, &keys[b].2)
}

/// The channel (index in `keys`) that is the quantifier of each channel: `quant...` by name, else the lowest Q3, among the channels `together` with it.
/// Channels the page supplied itself (`key.0` = `i64::MIN`) have no precursor and no quantifier.
fn quantifiers(keys: &[Channel], pol: &[i8]) -> Vec<Option<usize>> {
    (0..keys.len())
        .map(|c| {
            if keys[c].0 .0 == i64::MIN {
                return None;
            }
            let mine = (0..keys.len()).filter(|&o| together(keys, pol, o, c));
            let named = mine
                .clone()
                .find(|&o| keys[o].2.trim().to_lowercase().starts_with("quant"));
            named.or_else(|| mine.min_by_key(|&o| keys[o].0 .1))
        })
        .collect()
}

/// Fills `ion` of every row. `rows` are the measured windows by channel (`.0` is the index in `keys`).
pub(super) fn fill(rows: &mut [(usize, Row)], samples: &[Sample], keys: &[Channel]) {
    let pol: Vec<i8> = (keys.iter())
        .map(|k| {
            (samples.iter().flat_map(|s| &s.1))
                .find(|t| key_of(t) == k.0)
                .map_or(0, |t| t.pol)
        })
        .collect();
    let quant = quantifiers(keys, &pol);
    // two channels of one pair of masses (the same transition in two time windows) are the same ion
    let same_ions =
        |a: usize, b: usize| (keys[a].0 .0, keys[a].0 .1) == (keys[b].0 .0, keys[b].0 .1);
    // the ratio of each qualifier row to the nearest quantifier peak of its own file
    let mut ratio: Vec<Option<f64>> = vec![None; rows.len()];
    for (i, (ch, r)) in rows.iter().enumerate() {
        let Some(q) = quant[*ch].filter(|&q| !same_ions(q, *ch)) else {
            continue;
        };
        let best = rows
            .iter()
            .filter(|(c, o)| {
                same_ions(*c, q)
                    && together(keys, &pol, *c, *ch)
                    && o.file == r.file
                    && o.area > 0.0
            })
            .map(|(_, o)| o)
            .filter(|o| (o.apex - r.apex).abs() <= APEX_TOL)
            .min_by(|a, b| (a.apex - r.apex).abs().total_cmp(&(b.apex - r.apex).abs()));
        ratio[i] = best.filter(|_| r.area > 0.0).map(|o| r.area / o.area);
    }
    let is_std = |f: usize| matches!(samples[f].4.as_str(), "std" | "calibration" | "standard");
    // the reference of a qualifier channel: the median of its ratios in the standards
    let reference = |ch: usize| {
        let mut v: Vec<f64> = rows
            .iter()
            .enumerate()
            .filter(|(i, (c, r))| *c == ch && is_std(r.file) && ratio[*i].is_some())
            .filter_map(|(i, _)| ratio[i])
            .collect();
        median(&mut v).filter(|&m| m > 0.0)
    };
    let refs: Vec<Option<f64>> = (0..keys.len()).map(reference).collect();
    for (i, (ch, r)) in rows.iter_mut().enumerate() {
        let Some(v) = ratio[i] else { continue };
        let reference = refs[*ch];
        // relative to the most intense ion of the precursor: a qualifier above the quantifier counts as the top
        let top = (0..keys.len())
            .filter(|&o| quant[o] == quant[*ch])
            .filter_map(|o| refs[o])
            .fold(1.0f64, f64::max);
        let tol = reference.map(|m| eu_tol(m / top));
        let pass = reference
            .zip(tol)
            .map(|(m, t)| (v - m).abs() / m <= t + 1e-12);
        let pass40 = reference.map(|m| (v - m).abs() / m <= TOL_2021_808 + 1e-12);
        r.ion = Ion {
            ratio: Some(v),
            reference,
            tol,
            pass,
            pass40,
        };
    }
}
