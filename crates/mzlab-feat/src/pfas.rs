//! PFAS evidence arithmetic: mass defect per carbon against mass per carbon (MD/C, m/C), the choice of the candidate formula and the search of diagnostic fragment
//! ions, neutral losses and CF2 ladders in one MS2 spectrum. Masses come from `mzlab_core::elements`; the fragment and loss lists are data below.
//! Everything is EVIDENCE for a CANDIDATE (counts and ppm errors): nothing here says what an ion is. Used by `flow_pfas` (CLI, app and `.wasm`).

pub mod chlorine;
pub mod label;

use mzlab_core::elements::{mass_of, ELECTRON};

/// A fragment ion often seen in the MS2 of perfluoroalkyl substances; `pol` is the polarity of the ion (+1 or -1).
pub struct Fragment {
    pub id: &'static str,
    pub label: &'static str,
    pub parts: &'static [(&'static str, u32)],
    pub pol: i8,
}

/// A neutral loss (the difference between the precursor and a product ion) often seen for PFAS.
pub struct Loss {
    pub id: &'static str,
    pub label: &'static str,
    pub parts: &'static [(&'static str, u32)],
}

const fn frag(id: &'static str, parts: &'static [(&'static str, u32)], pol: i8) -> Fragment {
    Fragment {
        id,
        label: id,
        parts,
        pol,
    }
}

pub const FRAGMENTS: [Fragment; 18] = [
    frag("CF3", &[("C", 1), ("F", 3)], -1),
    frag("C2F5", &[("C", 2), ("F", 5)], -1),
    frag("C3F7", &[("C", 3), ("F", 7)], -1),
    frag("C4F9", &[("C", 4), ("F", 9)], -1),
    frag("C5F11", &[("C", 5), ("F", 11)], -1),
    frag("C6F13", &[("C", 6), ("F", 13)], -1),
    frag("C7F15", &[("C", 7), ("F", 15)], -1),
    frag("C8F17", &[("C", 8), ("F", 17)], -1),
    frag("FSO3", &[("F", 1), ("S", 1), ("O", 3)], -1),
    frag("SO3", &[("S", 1), ("O", 3)], -1),
    frag("CF3", &[("C", 1), ("F", 3)], 1),
    frag("C2F5", &[("C", 2), ("F", 5)], 1),
    frag("C3F7", &[("C", 3), ("F", 7)], 1),
    frag("C4F9", &[("C", 4), ("F", 9)], 1),
    frag("C5F11", &[("C", 5), ("F", 11)], 1),
    frag("C6F13", &[("C", 6), ("F", 13)], 1),
    frag("C7F15", &[("C", 7), ("F", 15)], 1),
    frag("C8F17", &[("C", 8), ("F", 17)], 1),
];

const fn loss(
    id: &'static str,
    label: &'static str,
    parts: &'static [(&'static str, u32)],
) -> Loss {
    Loss { id, label, parts }
}

/// The losses that only a labelled ion has, each with the unlabelled loss it is compared with.
pub const LABELLED: [(&str, &str); 2] = [("13CO2", "CO2"), ("HF13CO2", "HFCO2")];

pub const LOSSES: [Loss; 10] = [
    loss("HF", "HF", &[("H", 1), ("F", 1)]),
    loss("2HF", "2 HF", &[("H", 2), ("F", 2)]),
    loss("CO2", "CO2", &[("C", 1), ("O", 2)]),
    loss(
        "HFCO2",
        "HF + CO2",
        &[("H", 1), ("F", 1), ("C", 1), ("O", 2)],
    ),
    loss("CF2", "CF2", &[("C", 1), ("F", 2)]),
    loss("C2F4", "C2F4", &[("C", 2), ("F", 4)]),
    loss("C3F6", "C3F6", &[("C", 3), ("F", 6)]),
    loss("SO3", "SO3", &[("S", 1), ("O", 3)]),
    loss("13CO2", "13CO2", &[("13C", 1), ("O", 2)]),
    loss(
        "HF13CO2",
        "HF + 13CO2",
        &[("H", 1), ("F", 1), ("13C", 1), ("O", 2)],
    ),
];

/// Monoisotopic mass of a list of (element, count).
pub fn mass(parts: &[(&str, u32)]) -> f64 {
    parts
        .iter()
        .map(|(e, n)| mass_of(e).unwrap_or(0.0) * f64::from(*n))
        .sum()
}

/// The mass of the CF2 step between the members of a perfluoroalkyl ladder.
pub fn cf2() -> f64 {
    mass(&[("C", 1), ("F", 2)])
}

/// m/z of a fragment ion: the electron is added to an anion and taken from a cation.
pub fn fragment_mz(f: &Fragment) -> f64 {
    mass(f.parts) - f64::from(f.pol) * ELECTRON
}

/// The number of atoms of `el` in a formula written like `C8F15O2` (0 when there is none); `Cl` is never read as `C`.
pub fn atoms(formula: &str, el: &str) -> u32 {
    let b = formula.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_uppercase() {
            i += 1;
            continue;
        }
        let s = i;
        i += 1;
        while i < b.len() && b[i].is_ascii_lowercase() {
            i += 1;
        }
        let sym = &formula[s..i];
        let d = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if sym == el {
            return if d == i {
                1
            } else {
                formula[d..i].parse().unwrap_or(0)
            };
        }
    }
    0
}

/// A formula of the composition search: its text, its error in ppm and its rings plus double bonds.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub formula: String,
    pub ppm: f64,
    pub rdb: f64,
}

/// The candidate formula of an ion among the results of the composition search, for those with at least `min_f` fluorines and one carbon: the smallest
/// `(3 ppm / tol_ppm)^2 + rdb` (the first on a tie), with the number that passed. Inside the tolerance the error alone cannot choose: eight H and F against
/// five C and one O move the mass by less than 2 ppm. A perfluoroalkyl chain is saturated, so each ring or double bond costs as much as the error of one sigma.
pub fn pick_formula(results: &[Candidate], min_f: u32, tol_ppm: f64) -> Option<(Candidate, usize)> {
    let sigma = if tol_ppm > 0.0 { tol_ppm / 3.0 } else { 1.0 };
    let cost = |r: &Candidate| (r.ppm / sigma).powi(2) + r.rdb;
    let ok = || {
        results
            .iter()
            .filter(|r| atoms(&r.formula, "F") >= min_f && atoms(&r.formula, "C") > 0)
    };
    let best = ok().reduce(|b, r| if cost(b) <= cost(r) { b } else { r })?;
    Some((best.clone(), ok().count()))
}

/// Mass per carbon, mass defect (m/z minus its nearest integer) and mass defect per carbon of an ion with `c` carbons; None without carbons.
pub fn mdc(mz: f64, c: u32) -> Option<(f64, f64, f64)> {
    if c == 0 || mz.is_nan() || mz <= 0.0 {
        return None;
    }
    let md = mz - mz.round();
    Some((mz / f64::from(c), md / f64::from(c), md))
}

/// One matched fragment or loss: the expected m/z (a loss: the mass), the peak found, its error in ppm and its height in % of the base peak.
pub struct Hit {
    pub id: &'static str,
    pub label: &'static str,
    pub expected: f64,
    pub observed: f64,
    pub ppm: f64,
    pub rel: f64,
}

/// The evidence of one MS2 spectrum.
pub struct Evidence {
    pub frags: Vec<Hit>,
    pub losses: Vec<Hit>,
    pub cf2: usize,
    pub peaks: usize,
}

impl Evidence {
    /// Fragments + losses + 1 when there is a CF2 ladder.
    pub fn n(&self) -> usize {
        self.frags.len() + self.losses.len() + usize::from(self.cf2 > 0)
    }
}

/// The tolerance on a product ion: `ppm` of its m/z, or `da` when that is wider (a low m/z is off by about the same millidaltons as a high one, many ppm).
#[derive(Clone, Copy)]
pub struct Tol {
    pub ppm: f64,
    pub da: f64,
}

impl Tol {
    fn at(self, mz: f64) -> f64 {
        (self.ppm * 1e-6 * mz).max(self.da)
    }
}

/// Pairs of peaks that differ by CF2 (a ladder of perfluoroalkyl fragments), the upper one not above `ceiling`.
fn ladder(pk: &[(f64, f64)], tol: Tol, ceiling: f64) -> usize {
    let step = cf2();
    let mut n = 0;
    for i in 0..pk.len() {
        for j in i + 1..pk.len() {
            let (lo, hi) = (pk[i].0, pk[j].0);
            if hi <= ceiling + tol.at(ceiling) && (hi - lo - step).abs() <= tol.at(hi) {
                n += 1;
            }
        }
    }
    n
}

/// Diagnostic fragments and neutral losses of one MS2 spectrum (centroids `mz`, `y`) of the precursor `prec` with charge `z` and polarity `pol`. `tol` is the tolerance on a
/// product ion, `min_rel` the smallest peak in % of the base peak; the closest peak inside the tolerance counts (the first on a tie).
pub fn search(
    mz: &[f64],
    y: &[f64],
    prec: f64,
    z: u8,
    pol: i8,
    tol: Tol,
    min_rel: f64,
) -> Evidence {
    let top = y.iter().fold(0.0_f64, |a, v| a.max(*v));
    let pk: Vec<(f64, f64)> = mz
        .iter()
        .zip(y)
        .map(|(m, v)| (*m, if top > 0.0 { 100.0 * v / top } else { 0.0 }))
        .filter(|p| p.1 >= min_rel)
        .collect();
    let near = |target: f64| {
        let mut best: Option<(f64, f64)> = None;
        for &p in &pk {
            let d = p.0 - target;
            if d.abs() <= tol.at(target) && best.is_none_or(|b| d.abs() < (b.0 - target).abs()) {
                best = Some(p);
            }
        }
        best
    };
    // a product ion cannot be heavier than its ion: a wide isolation window (all-ions) also holds what breaks off heavier ions
    let ceiling = prec * f64::from(z.max(1));
    let fits = |m: f64| m <= ceiling + tol.at(ceiling);
    let mut ev = Evidence {
        frags: vec![],
        losses: vec![],
        cf2: 0,
        peaks: pk.len(),
    };
    for f in FRAGMENTS.iter().filter(|f| f.pol == pol) {
        let m = fragment_mz(f);
        if let Some(p) = near(m).filter(|p| fits(p.0)) {
            ev.frags.push(Hit {
                id: f.id,
                label: f.label,
                expected: m,
                observed: p.0,
                ppm: (p.0 - m) / m * 1e6,
                rel: p.1,
            });
        }
    }
    for l in &LOSSES {
        let dm = mass(l.parts);
        let t = prec - dm;
        if let Some(p) = near(t).filter(|_| dm > 1.0) {
            ev.losses.push(Hit {
                id: l.id,
                label: l.label,
                expected: dm,
                observed: p.0,
                ppm: (p.0 - t) / t * 1e6,
                rel: p.1,
            });
        }
    }
    // the M+1 of an unlabelled acid loses 13CO2 too, less often than CO2: the loss counts when it is the higher of the two
    let rel = |id: &str| ev.losses.iter().find(|h| h.id == id).map_or(0.0, |h| h.rel);
    let out: Vec<&str> = LABELLED
        .iter()
        .filter(|(l, u)| rel(l) <= rel(u))
        .map(|x| x.0)
        .collect();
    ev.losses.retain(|h| !out.contains(&h.id));
    ev.cf2 = ladder(&pk, tol, ceiling);
    ev
}

#[cfg(test)]
#[path = "pfas_tests.rs"]
mod tests;
