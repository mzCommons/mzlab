//! One result of `compose`: the numbers of a candidate, its isotope pattern and fragment fit, and the combined score that sorts them.

use super::search::{Cand, Found};
use super::{base_of, format_formula, ion_mass, isotope_ratios, Counts, Ion, Opts, RULES};
use crate::error::Result;
use crate::isoscore::{combined, fragment_constraint, isotope_score, Frag, IsoOpts, IsoScore};
use crate::json::round;

pub(super) struct Res {
    pub formula: String,
    pub neutral: Option<String>,
    pub mz_calc: f64,
    pub delta_mda: f64,
    pub delta_ppm: f64,
    pub rdb: f64,
    pub bad: Vec<&'static str>,
    pub t1: f64,
    pub t2: f64,
    pub errs: Option<(Option<f64>, Option<f64>, bool)>,
    pub iso: Option<IsoScore>,
    pub mass_t: f64,
    pub iso_t: Option<f64>,
    pub frag_t: Option<f64>,
    pub plaus: f64,
    /// The plausibility of the composition, and the same without its fluorine (equal below three F).
    usual: (f64, f64),
    pub total: f64,
    pub frag: Option<Frag>,
}

/// The errors of the measured M+1 and M+2 ratios against the calculated ones, and whether both are within the tolerance.
fn ratio_errors(o: &Opts, t1: f64, t2: f64) -> Option<(Option<f64>, Option<f64>, bool)> {
    if o.m1.is_none() && o.m2.is_none() {
        return None;
    }
    let e1 = o.m1.map(|m| (m - t1).abs() / t1.max(1e-9));
    let e2 = o.m2.map(|m| (m - t2).abs() / t2.max(1e-9));
    Some((
        e1.map(|e| round(e, 3)),
        e2.map(|e| round(e, 3)),
        [e1, e2].iter().flatten().all(|e| *e <= o.iso_tol),
    ))
}

fn isotopes(o: &Opts, counts: &Counts, z: i32) -> Result<Option<IsoScore>> {
    if o.obs.is_empty() {
        return Ok(None);
    }
    let io = IsoOpts {
        r200: o.r200,
        sigma_ppm: o.sigma_ppm,
        sigma_int: o.sigma_int,
        min_rel: o.iso_min_rel,
        noise_rel: o.iso_noise_rel,
        norm: o.norm,
    };
    isotope_score(counts, z, &o.obs, &io).map(Some)
}

/// What the fluorine of a molecule with three F or more can cost the score at most: many drugs and pesticides carry CF3 groups, and a formula of that kind
/// that fits clearly better than the others must not lose for its F alone.
const F_COST_MAX: f64 = 0.12;

/// How usual the composition of a neutral molecule is, 0 to 1. Each P, S, Cl, Br or I atom costs 10 %; F too, when there is no more F than H (a
/// perfluorinated chain pays nothing). N, O or those atoms above 0.8 per carbon cost more. It orders the candidates and removes none.
/// The second number is the same without the fluorine of a molecule with three F or more (else the first one again).
fn plausibility(neutral: &Counts) -> (f64, f64) {
    let n = |el: &str| {
        let of = neutral.iter().filter(|(e, _)| base_of(e) == el);
        of.map(|(_, k)| *k).sum::<i64>() as f64
    };
    let mut rare = n("P") + n("S") + n("Cl") + n("Br") + n("I");
    let fluorine = if n("F") <= n("H") { n("F") } else { 0.0 };
    let carbon = n("C").max(1.0);
    let over = |atoms: f64| (atoms / carbon - 0.8).max(0.0);
    let (crowded_n, crowded_o) = (over(n("N")), over(n("O")));
    let factor = |rare: f64| libm::exp(-(0.1 * rare + 0.5 * (crowded_n + crowded_o + over(rare))));
    let full = factor(rare + fluorine);
    let without = if n("F") >= 3.0 { factor(rare) } else { full };
    (full, without)
}

/// The factor that multiplies a score of mass, isotopes and MS2 fragments: the plausibility, but the fluorine takes `F_COST_MAX` points off at most.
fn applied((full, without): (f64, f64), fit: f64) -> f64 {
    if without > full && fit > 0.0 {
        full.max(without - F_COST_MAX / fit)
    } else {
        full
    }
}

/// The result of candidate `c`, with the score of mass and isotopes; the fragments come after, for the best ones only (`rank`).
pub(super) fn result(mz: f64, o: &Opts, ion: &Ion, found: &Found, c: &Cand) -> Result<Res> {
    let x = found.row(c);
    let named = |v: &mut dyn Iterator<Item = i64>| -> Counts {
        let all = found.syms.iter().cloned().zip(v);
        all.filter(|(_, v)| *v != 0).collect()
    };
    let counts = named(&mut x.iter().copied());
    let calc = ion_mass(&counts, ion.z);
    // observed - theoretical, as everywhere (study item A3)
    let d_da = mz - calc;
    let (t1, t2) = isotope_ratios(&counts);
    let iso = isotopes(o, &counts, ion.z)?;
    let delta_ppm = round(d_da / calc * 1e6, 3);
    let iso_t = iso.as_ref().map(|s| round(s.score, 4));
    let mass = mass_t_raw(delta_ppm, o.sigma_ppm);
    // the molecule, not the ion: without the atoms of the adduct
    let molecule =
        (!ion.add.is_empty()).then(|| named(&mut x.iter().zip(&found.added).map(|(v, d)| v - d)));
    let usual = plausibility(molecule.as_ref().unwrap_or(&counts));
    let fit = combined(mass, iso_t, None, o.weights);
    let plaus = applied(usual, fit);
    Ok(Res {
        formula: format_formula(&counts),
        neutral: molecule.as_ref().map(|m| format_formula(m)),
        mz_calc: round(calc, 5),
        // + 0.0: an error that rounds to minus zero is written `0`
        delta_mda: round(d_da * 1000.0, 3) + 0.0,
        delta_ppm,
        rdb: c.r_db,
        bad: RULES
            .iter()
            .enumerate()
            .filter(|(i, _)| (c.failed & (1 << i)) != 0)
            .map(|(_, r)| *r)
            .collect(),
        t1,
        t2,
        errs: ratio_errors(o, t1, t2),
        iso,
        mass_t: round(mass, 4),
        iso_t,
        frag_t: None,
        plaus,
        usual,
        total: if o.scored() {
            round(fit * plaus, 4)
        } else {
            0.0
        },
        frag: None,
    })
}

/// By score, with the results that break LEWIS after the others when the ion has adduct atoms: the neutral of [M+H]+ with an odd number of electrons is a
/// radical, so another formula of the list is likelier. It is kept, as a fragment made in the source can be one.
fn sort(res: &mut [Res]) {
    let radical = |r: &Res| r.neutral.is_some() && r.bad.contains(&"LEWIS");
    crate::sortc::slice_by(res, |a, b| {
        radical(a)
            .cmp(&radical(b))
            .then(b.total.total_cmp(&a.total))
    });
}

/// Sorts the results by score, adds the fragment fit to the best ones and cuts the list; the number of results under `min_fit` that were dropped.
pub(super) fn rank(res: &mut Vec<Res>, o: &Opts, z: i32) -> Result<usize> {
    sort(res);
    if !o.frags.is_empty() {
        res.truncate(o.max_results.max(40));
        let ppm = o
            .frag_ppm
            .filter(|p| *p != 0.0)
            .unwrap_or(if o.unit == "ppm" {
                o.tol.max(5.0)
            } else {
                10.0
            });
        for r in res.iter_mut() {
            let f = fragment_constraint(&r.formula, z, &o.frags, ppm, 50.0)?;
            r.frag_t = f.explained.map(|v| round(v, 4));
            let fit = combined(r.mass_t, r.iso_t, f.explained, o.weights);
            r.plaus = applied(r.usual, fit);
            r.total = round(fit * r.plaus, 4);
            r.frag = Some(f);
        }
        sort(res);
    }
    res.truncate(o.max_results);
    let n = res.len();
    res.retain(|r| r.total * 100.0 >= o.min_fit);
    Ok(n - res.len())
}

/// The Gaussian mass term of the combined score, from the rounded error in ppm.
fn mass_t_raw(delta_ppm: f64, sigma_ppm: f64) -> f64 {
    libm::exp(-0.5 * (delta_ppm / sigma_ppm).powi(2))
}

#[cfg(test)]
#[path = "plausibility_tests.rs"]
mod plausibility_tests;
