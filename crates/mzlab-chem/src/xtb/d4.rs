//! Self-consistent DFT-D4 dispersion of GFN2-xTB (tblite, dftd4): the part of `sci_form_qm::xtb::d4` (3.3.0, MIT, see LICENSE-sci-form)
//! that `System` calls, operation for operation. The original links its reference tables for Z 1-118 (195 kB); here the compiler copies
//! out of the same tables only the rows of `ELEMENTS`, the elements `System::new` accepts, so no number is written twice.

use super::ELEMENTS;
use crate::fm;
use sci_form_qm::xtb::d4_data as data;
use sci_form_qm::xtb::d4_data::{MAX_REF, MAX_SEC, NFREQ};

const S8: f64 = 2.7;
const A1: f64 = 0.52;
const A2: f64 = 5.0;
const S9: f64 = 5.0;
/// Gaussian weighting factor and the two parameters of the charge scaling.
const WF: f64 = 6.0;
const GA: f64 = 3.0;
const GC: f64 = 2.0;
/// Cutoffs (bohr) of the coordination number with the three-body term, and of the pairs.
const CUTOFF_CN: f64 = 25.0;
const CUTOFF_PAIR: f64 = 50.0;

type Refs = [f64; MAX_REF];

/// The reference data of one element.
struct Element {
    r4r2: f64,
    hardness: f64,
    zeff: f64,
    rcov: f64,
    en: f64,
    nref: usize,
    cn: Refs,
    covcn: Refs,
    q: Refs,
    h: Refs,
    hcount: Refs,
    scale: Refs,
    /// Reference system (1-based, 0 = none) whose share is taken off the polarisability.
    sys: [usize; MAX_REF],
    alpha: [[f64; NFREQ]; MAX_REF],
}

/// Values `row * N` to `row * N + N` of a flat table.
const fn row<const N: usize>(table: &[f64], row: usize) -> [f64; N] {
    let mut out = [0.0; N];
    let mut k = 0;
    while k < N {
        out[k] = table[row * N + k];
        k += 1;
    }
    out
}

const fn element(z: u8) -> Element {
    let i = z as usize - 1;
    let (mut sys, mut alpha) = ([0; MAX_REF], [[0.0; NFREQ]; MAX_REF]);
    let mut r = 0;
    while r < MAX_REF {
        sys[r] = data::REFSYS[i * MAX_REF + r];
        alpha[r] = row(&data::ALPHAIW, i * MAX_REF + r);
        r += 1;
    }
    Element {
        r4r2: data::R4R2[i],
        hardness: data::CHEMICAL_HARDNESS[i],
        zeff: data::EFFECTIVE_NUCLEAR_CHARGE[i],
        rcov: data::COVRAD_D3[i],
        en: data::PAULING_EN[i],
        nref: data::REFN[i],
        cn: row(&data::REFCN, i),
        covcn: row(&data::REFCOVCN, i),
        q: row(&data::REFQ_GFN2, i),
        h: row(&data::REFH, i),
        hcount: row(&data::HCOUNT, i),
        scale: row(&data::ASCALE, i),
        sys,
        alpha,
    }
}

static DATA: [Element; ELEMENTS.len()] = {
    let mut out = [const { element(ELEMENTS[0]) }; ELEMENTS.len()];
    let mut i = 1;
    while i < ELEMENTS.len() {
        out[i] = element(ELEMENTS[i]);
        i += 1;
    }
    out
};

/// Everything that depends on the geometry alone; the charges come with `weight_references`.
pub struct D4Model {
    /// Index in `DATA` of each atom.
    el: Vec<usize>,
    cn: Vec<f64>,
    /// Reference C6 per pair of elements and references, indexed by `c6_at`.
    c6: Vec<f64>,
    /// Damped dispersion matrix, indexed by `disp_at`.
    disp: Vec<f64>,
}

/// Weight of each reference of each atom, and its derivative with respect to the charge of the atom.
pub struct Weights {
    w: Vec<Refs>,
    dq: Vec<Refs>,
}

fn c6_at(i: usize, j: usize, ri: usize, rj: usize) -> usize {
    ((i * ELEMENTS.len() + j) * MAX_REF + ri) * MAX_REF + rj
}

fn dist2(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

impl D4Model {
    /// `el` holds only atomic numbers of `ELEMENTS` (checked by `System::new`); positions in bohr.
    pub fn new(el: &[u8], pos: &[[f64; 3]]) -> D4Model {
        let el: Vec<usize> = el
            .iter()
            .filter_map(|z| ELEMENTS.iter().position(|e| e == z))
            .collect();
        let used: Vec<usize> = (0..ELEMENTS.len()).filter(|i| el.contains(i)).collect();
        let alpha: Vec<_> = DATA.iter().map(scaled_alpha).collect();
        let mut c6 = vec![0.0; (ELEMENTS.len() * MAX_REF).pow(2)];
        for &i in &used {
            for &j in &used {
                for ri in 0..DATA[i].nref {
                    for rj in 0..DATA[j].nref {
                        // Casimir-Polder
                        let v = (0..NFREQ).fold(0.0, |s, k| {
                            s + data::CP_WEIGHTS[k] * alpha[i][ri][k] * alpha[j][rj][k]
                        });
                        c6[c6_at(i, j, ri, rj)] = v * (3.0 / std::f64::consts::PI);
                    }
                }
            }
        }
        let mut m = D4Model {
            cn: coordination(&el, pos),
            disp: vec![0.0; (el.len() * MAX_REF).pow(2)],
            el,
            c6,
        };
        for a in 0..m.el.len() {
            for b in 0..=a {
                let r2 = dist2(&pos[a], &pos[b]);
                if !(1e-15..=CUTOFF_PAIR * CUTOFF_PAIR).contains(&r2) {
                    continue;
                }
                let (i, j) = (m.el[a], m.el[b]);
                let rr = 3.0 * DATA[i].r4r2 * DATA[j].r4r2;
                let r0 = A1 * rr.sqrt() + A2;
                let t6 = 1.0 / (r2.powi(3) + r0.powi(6));
                let t8 = 1.0 / (r2.powi(4) + r0.powi(8));
                let de = -(t6 + S8 * rr * t8);
                for ri in 0..DATA[i].nref {
                    for rj in 0..DATA[j].nref {
                        let v = de * m.c6[c6_at(i, j, ri, rj)];
                        let (ab, ba) = (m.disp_at(a, ri, b, rj), m.disp_at(b, rj, a, ri));
                        m.disp[ab] = v;
                        m.disp[ba] = v;
                    }
                }
            }
        }
        m
    }

    fn disp_at(&self, a: usize, ra: usize, b: usize, rb: usize) -> usize {
        ((a * MAX_REF + ra) * self.el.len() + b) * MAX_REF + rb
    }

    pub fn weight_references(&self, charges: &[f64]) -> Weights {
        let n = self.el.len();
        let (mut w, mut dq) = (vec![[0.0; MAX_REF]; n], vec![[0.0; MAX_REF]; n]);
        for a in 0..n {
            let e = &DATA[self.el[a]];
            // references with the same rounded coordination number share it: more Gaussians each
            let near = |r: usize| (e.cn[r].round() as usize).min(19);
            let gauss = |r: usize| {
                let same = (0..e.nref).filter(|&s| near(s) == near(r)).count();
                let c = same + usize::from(near(r) == 0);
                let d = self.cn[a] - e.covcn[r];
                (1..=c * (c + 1) / 2).map(move |k| fm::exp(-(k as f64 * WF) * d * d))
            };
            let mut norm = 0.0;
            for r in 0..e.nref {
                gauss(r).for_each(|g| norm += g);
            }
            let inv = if norm > 1e-150 { 1.0 / norm } else { 0.0 };
            for r in 0..e.nref {
                let mut g = gauss(r).fold(0.0, |s, g| s + g) * inv;
                if !g.is_finite() || inv == 0.0 {
                    let top = e.covcn[..e.nref].iter().copied().fold(f64::MIN, f64::max);
                    g = f64::from(u8::from((top - e.covcn[r]).abs() < 1e-12));
                }
                let (qref, q) = (e.q[r] + e.zeff, charges[a] + e.zeff);
                let c = e.hardness * GC;
                w[a][r] = g * zeta(c, qref, q);
                dq[a][r] = g * dzeta(c, qref, q);
            }
        }
        Weights { w, dq }
    }

    /// Potential on reference `ra` of atom `a` from the weights of every atom.
    fn field(&self, w: &Weights, a: usize, ra: usize) -> f64 {
        let mut v = 0.0;
        for (b, wb) in w.w.iter().enumerate() {
            let at = self.disp_at(a, ra, b, 0);
            for (d, x) in self.disp[at..].iter().zip(&wb[..DATA[self.el[b]].nref]) {
                v += d * x;
            }
        }
        v
    }

    /// Potential of each atom (Hartree per unit charge).
    pub fn get_potential(&self, w: &Weights) -> Vec<f64> {
        (0..self.el.len())
            .map(|a| {
                (0..DATA[self.el[a]].nref).fold(0.0, |s, r| s + self.field(w, a, r) * w.dq[a][r])
            })
            .collect()
    }

    /// Two-body energy (Hartree).
    pub fn get_energy(&self, w: &Weights) -> f64 {
        let mut e = 0.0;
        for a in 0..self.el.len() {
            for r in 0..DATA[self.el[a]].nref {
                e += 0.5 * self.field(w, a, r) * w.w[a][r];
            }
        }
        e
    }

    /// Three-body energy (Hartree) with the weights of the neutral atoms.
    pub fn get_atm_energy(&self, pos: &[[f64; 3]]) -> f64 {
        let n = self.el.len();
        let w = self.weight_references(&vec![0.0; n]).w;
        let c6 = |a: usize, b: usize| {
            let (i, j) = (self.el[a], self.el[b]);
            let mut v = 0.0;
            for ri in 0..DATA[i].nref {
                for rj in 0..DATA[j].nref {
                    v += w[a][ri] * w[b][rj] * self.c6[c6_at(i, j, ri, rj)];
                }
            }
            v
        };
        let r0 = |a: usize, b: usize| {
            A1 * (3.0 * DATA[self.el[a]].r4r2 * DATA[self.el[b]].r4r2).sqrt() + A2
        };
        // C6 of each atom with every earlier one
        let c6: Vec<Vec<f64>> = (0..n).map(|a| (0..a).map(|b| c6(a, b)).collect()).collect();
        let near = 1e-15..=CUTOFF_CN * CUTOFF_CN;
        let mut energy = 0.0;
        for a in 0..n {
            for b in 0..a {
                let ab = [0, 1, 2].map(|k| pos[b][k] - pos[a][k]);
                let r2ab = dot(&ab);
                if !near.contains(&r2ab) {
                    continue;
                }
                for c in 0..b {
                    let ac = [0, 1, 2].map(|k| pos[c][k] - pos[a][k]);
                    let bc = [0, 1, 2].map(|k| ac[k] - ab[k]);
                    let (r2ac, r2bc) = (dot(&ac), dot(&bc));
                    if !near.contains(&r2ac) || !near.contains(&r2bc) {
                        continue;
                    }
                    let c9 = -S9 * (c6[a][b] * c6[a][c] * c6[b][c]).abs().sqrt();
                    let r2 = r2ab * r2ac * r2bc;
                    let r1 = r2.sqrt();
                    let r3 = r2 * r1;
                    let damp = 1.0
                        / (1.0 + 6.0 * fm::pow(r0(a, b) * r0(c, a) * r0(c, b) / r1, 16.0 / 3.0));
                    let angle =
                        0.375 * (r2ab + r2bc - r2ac) * (r2ab - r2bc + r2ac) * (-r2ab + r2bc + r2ac)
                            / (r3 * r2)
                            + 1.0 / r3;
                    energy -= 6.0 * (angle * damp * c9 / 6.0);
                }
            }
        }
        energy
    }
}

fn dot(v: &[f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

fn zeta(c: f64, qref: f64, q: f64) -> f64 {
    if q < 0.0 {
        return fm::exp(GA);
    }
    fm::exp(GA * (1.0 - fm::exp(c * (1.0 - qref / q))))
}

fn dzeta(c: f64, qref: f64, q: f64) -> f64 {
    if q < 0.0 {
        return 0.0;
    }
    -GA * c * fm::exp(c * (1.0 - qref / q)) * zeta(c, qref, q) * qref / (q * q)
}

/// Coordination numbers: error-function count, scaled by the difference in electronegativity.
fn coordination(el: &[usize], pos: &[[f64; 3]]) -> Vec<f64> {
    let count = |a: usize, b: usize| {
        let r2 = dist2(&pos[a], &pos[b]);
        if a == b || !(1e-15..=CUTOFF_CN * CUTOFF_CN).contains(&r2) {
            return None;
        }
        let (i, j) = (&DATA[el[a]], &DATA[el[b]]);
        let den = (i.en - j.en).abs() + 19.08857;
        let scale = 4.10451 * fm::exp(-den * den / (2.0 * 11.28174 * 11.28174));
        Some(scale * (0.5 * erf(-7.5 * (r2.sqrt() / (i.rcov + j.rcov) - 1.0)) + 0.5))
    };
    (0..el.len())
        .map(|a| {
            (0..el.len())
                .filter_map(|b| count(a, b))
                .fold(0.0, |s, v| s + v)
        })
        .collect()
}

/// Error function (Abramowitz and Stegun 7.1.26), as in the original.
fn erf(x: f64) -> f64 {
    let sign = if x >= 0.0 { 1.0 } else { -1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t3 * t;
    let t5 = t4 * t;
    let poly =
        0.254829592 * t - 0.284496736 * t2 + 1.421413741 * t3 - 1.453152027 * t4 + 1.061405429 * t5;
    sign * (1.0 - poly * fm::exp(-x * x))
}

/// Reference polarisabilities without the share of the partner atoms.
fn scaled_alpha(e: &Element) -> [[f64; NFREQ]; MAX_REF] {
    let mut out = [[0.0; NFREQ]; MAX_REF];
    for (r, row) in out.iter_mut().enumerate().take(e.nref) {
        let share = match e.sys[r] {
            0 => None,
            s => {
                let zeff = data::EFFECTIVE_NUCLEAR_CHARGE[s - 1];
                let z = zeta(data::CHEMICAL_HARDNESS[s - 1] * GC, zeff, e.h[r] + zeff);
                (s <= MAX_SEC).then_some((s - 1, z))
            }
        };
        for (k, v) in row.iter_mut().enumerate() {
            let off = share.map_or(0.0, |(s, z)| {
                data::SSCALE[s] * data::SECAIW[s * NFREQ + k] * z
            });
            *v = (e.scale[r] * (e.alpha[r][k] - e.hcount[r] * off)).max(0.0);
        }
    }
    out
}

#[cfg(test)]
#[path = "d4_tests.rs"]
mod tests;
