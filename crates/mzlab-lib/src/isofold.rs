//! The isotope peaks of the fragments of a scan whose isolation window holds an isotope peak of its precursor (M+1, M+2...). Each fragment is then two or three
//! peaks, and a library spectrum of M alone has one: the right compound scores low. The peaks of one fragment add up to what M alone would give, so they
//! are joined on the lightest one. A window that holds M alone leaves the spectrum as it is. Measured in `docs/agenti/library-isotopes.md`.

use crate::frag_tol::FragTol;
use mzlab_core::elements::C13_STEP;
use mzlab_core::isolated_ion::{isotope_isolated, isotope_reach};
use mzlab_picchi::sortc;

/// Two peaks of one scan are one fragment and its isotope within this (Da, or ppm when wider): hydrogen lies 4.5 mDa from 13C.
const NEAR_DA: f64 = 0.002;
const NEAR_PPM: f64 = 5.0;
/// A fragment tolerance above this (Da) is unit resolution, where an isotope and a hydrogen are the same peak.
const MAX_FRAG_DA: f64 = 0.02;
/// M counts as fully in the window when it lies this far (Da) from its edge.
const EDGE: f64 = 0.3;
/// A fragment under this share of the base peak takes no isotope peak: noise would.
const FLOOR: f64 = 0.01;
/// 34S, 37Cl and 81Br above the light isotope: they come with the second neutron.
const HEAVY: [f64; 3] = [1.99580, 1.99705, 1.99795];
/// The precursor region that the cleaning of a spectrum cuts away (`CleanOpts::precursor_removal_da`).
const REGION: f64 = 1.6;

/// The isolation window (m/z) of a scan and its monoisotopic precursor with the charge (0 = not stated, read as 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Isolation {
    pub prec: f64,
    pub lo: f64,
    pub hi: f64,
    pub charge: u32,
}

/// What the window holds of the isotope pattern of the precursor, and what joining the peaks did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Isotopes {
    /// The isotope peak nearest to the middle of the window: 0 is M, 1 is M+1.
    pub isolated: u8,
    /// Whether M itself lies in the window.
    pub mono: bool,
    /// Share of the fragment intensity that was moved.
    pub joined: f64,
}

impl Isolation {
    fn charge(&self) -> Option<i64> {
        Some(self.charge.into())
    }

    /// The highest isotope peak of the precursor in the window, `None` when it holds none above M.
    fn reach(&self) -> Option<u8> {
        isotope_reach(self.prec, self.charge(), (self.lo, self.hi))
    }
}

/// The steps (Da, charge 1) from a fragment to its isotope peaks up to `reach` neutrons; `true` marks those of a heavy atom.
fn steps(reach: u8) -> Vec<(f64, bool)> {
    let mut out = Vec::new();
    for k in 1..=reach {
        out.push((f64::from(k) * C13_STEP, false));
        if k >= 2 {
            let rest = f64::from(k - 2) * C13_STEP;
            out.extend(HEAVY.iter().map(|h| (h + rest, true)));
        }
    }
    out
}

/// The spectrum `mz`, `it` with the isotope peaks of each fragment joined on its lightest one; `None` when the window holds no
/// isotope peak above M, or the fragment tolerance is one of unit resolution.
pub fn join(
    mz: &[f64],
    it: &[f64],
    w: Isolation,
    frag: FragTol,
) -> Option<(Vec<f64>, Vec<f64>, Isotopes)> {
    let prec = w.prec;
    let reach = w.reach()?;
    if prec.is_nan() || prec <= 0.0 || frag.at(prec) > MAX_FRAG_DA {
        return None;
    }
    let mut p: Vec<(f64, f64)> = (mz.iter().copied().zip(it.iter().copied()))
        .filter(|(m, i)| m.is_finite() && i.is_finite() && *m > 0.0 && *i > 0.0)
        .collect();
    sortc::by(&mut p, |a, b| a.0.total_cmp(&b.0));
    let end = p.partition_point(|x| x.0 < prec - REGION);
    let floor = FLOOR * p[..end].iter().fold(0.0f64, |a, x| a.max(x.1));
    let total: f64 = p[..end].iter().map(|x| x.1).sum();
    let steps = steps(reach);
    let full = w.lo + EDGE <= prec && prec <= w.hi;
    let mass = prec * f64::from(w.charge.max(1));
    let mut sum: Vec<f64> = p.iter().map(|x| x.1).collect();
    let mut gone = vec![false; p.len()];
    let mut moved = 0.0;
    for a in 0..end {
        let (base, height) = p[a];
        if gone[a] || height < floor {
            continue;
        }
        let near = NEAR_DA.max(base * NEAR_PPM * 1e-6);
        for z in 1..=w.charge.clamp(1, 3) {
            let z = f64::from(z);
            let most = most(base * z, mass, full);
            for &(step, heavy) in &steps {
                let at = base + step / z;
                let from = p.partition_point(|x| x.0 < at - near);
                for b in from..end {
                    if p[b].0 > at + near {
                        break;
                    }
                    if !gone[b] && (heavy || p[b].1 <= most * height) {
                        gone[b] = true;
                        sum[a] += p[b].1;
                        moved += p[b].1;
                    }
                }
            }
        }
    }
    let (m, i) = (p.iter().zip(&sum).zip(&gone))
        .filter(|(_, g)| !**g)
        .map(|((x, s), _)| (x.0, *s))
        .unzip();
    let found = Isotopes {
        isolated: isotope_isolated(prec, w.charge(), (w.lo, w.hi)),
        mono: (w.lo..=w.hi).contains(&prec),
        joined: if total > 0.0 { moved / total } else { 0.0 },
    };
    Some((m, i, found))
}

/// The most intense a 13C peak can be over its fragment. With M in the window: the natural abundance of the carbons a fragment of that mass can hold. On an
/// isotope peak alone: the odds that the heavy atom stayed in the fragment, from its share of the mass (taken twice, as carbon is not spread evenly).
fn most(fragment: f64, mass: f64, full: bool) -> f64 {
    if full {
        return 0.0014 * fragment + 0.02;
    }
    let odds = (2.0 * fragment / mass).min(0.95);
    odds / (1.0 - odds)
}

#[cfg(test)]
#[path = "isofold_tests.rs"]
mod tests;
