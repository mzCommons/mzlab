//! The Fukui functions as electron densities, not only as one number per atom: rho(N+1) - rho(N) and rho(N) - rho(N-1) of the three GFN2-xTB
//! states on the basis of xTB (valence only: the core cancels in the difference), summed along z (`project`: each map integrates to 1 over the
//! plane) or point by point in space (`sample`).
//! The contraction table repeats the values of sci-form-qm 3.3.0 `src/xtb/sto_overlap.rs` (private there; MIT, see LICENSE-sci-form); the test
//! `contraction_gives_the_overlap_of_the_engine` fails if they ever differ.

use super::{basis, Scf, System};
use crate::fm;
use nalgebra::DMatrix;

/// (n, l) of a shell and its gaussians: exponent for zeta = 1 and coefficient of the normalised primitive.
type Contraction = ((u8, u8), &'static [(f64, f64)]);
/// Every shell of `ELEMENTS`.
#[rustfmt::skip]
const STO: [Contraction; 12] = [
    ((1, 0), &[(2.227660584e+0, 1.543289673e-1), (4.057711562e-1, 5.353281423e-1), (1.098175104e-1, 4.446345422e-1)]),
    ((2, 0), &[(1.161525551e+1, -1.198411747e-2), (2.000243111e+0, -5.472052539e-2), (1.607280687e-1, 5.805587176e-1), (6.125744532e-2, 4.770079976e-1)]),
    ((2, 1), &[(1.798260992e+0, 5.713170255e-2), (4.662622228e-1, 2.857455515e-1), (1.643718620e-1, 5.517873105e-1), (6.543927065e-2, 2.632314924e-1)]),
    ((3, 0), &[(1.513265591e+0, -3.295496352e-2), (4.262497508e-1, -1.724516959e-1), (7.643320863e-2, 7.518511194e-1), (3.760545063e-2, 3.589627317e-1)]),
    ((3, 1), &[(1.853180239e+0, -1.434249391e-2), (1.915075719e-1, 2.755177589e-1), (8.655487938e-2, 5.846750879e-1), (4.184253862e-2, 2.144986514e-1)]),
    ((3, 2), &[(5.229112225e-1, 1.686596060e-1), (1.639595876e-1, 5.847984817e-1), (6.386630021e-2, 4.056779523e-1)]),
    ((4, 0), &[(3.242212833e-1, -1.120682822e-1), (1.663217177e-1, -2.845426863e-1), (5.081097451e-2, 8.909873788e-1), (2.829066600e-2, 3.517811205e-1)]),
    ((4, 1), &[(1.492607880e+0, -6.035216774e-3), (4.327619272e-1, -6.013310874e-2), (7.553156064e-2, 6.451518200e-1), (3.706272183e-2, 4.117923820e-1)]),
    ((4, 2), &[(1.777717219e-1, 2.308552718e-1), (8.040647350e-2, 6.042409177e-1), (3.949855551e-2, 2.595768926e-1)]),
    ((5, 0), &[(8.602284252e-1, 1.103657561e-2), (1.189050200e-1, -5.606519023e-1), (3.446076176e-2, 1.179429987e+0), (1.974798796e-2, 1.734974376e-1)]),
    ((5, 1), &[(3.962838833e-1, -1.801459207e-2), (1.838858552e-1, -1.360777372e-1), (4.943555157e-2, 7.533973719e-1), (2.750222273e-2, 3.409304859e-1)]),
    ((5, 2), &[(4.913352950e-1, -2.010175008e-2), (7.329090601e-2, 5.899370608e-1), (3.594209290e-2, 4.658445960e-1)]),
];

/// The box of a map in bohr: first point, step and number of points along x, y and z (the direction of the sum).
pub struct Grid {
    pub origin: [f64; 3],
    pub step: f64,
    pub n: [usize; 3],
}

/// One cartesian gaussian of a basis function: powers of x, y, z, exponent and factor (normalisation included).
struct Prim {
    pow: [u8; 3],
    alpha: f64,
    c: f64,
}

/// Cartesian terms of the real function (l, m), in the order of the engine's integrals.
fn cartesian(l: u8, m: u8) -> Vec<([u8; 3], f64)> {
    let mut one = [0; 3];
    match (l, m) {
        (0, _) => vec![(one, 1.0)],
        (1, _) => {
            one[m as usize] = 1;
            vec![(one, 1.0)]
        }
        (_, 0) => vec![([1, 1, 0], 1.0)],
        (_, 1) => vec![([1, 0, 1], 1.0)],
        (_, 2) => vec![([0, 1, 1], 1.0)],
        (_, 3) => {
            let s = 0.75_f64.sqrt();
            vec![([2, 0, 0], s), ([0, 2, 0], -s)]
        }
        _ => vec![([2, 0, 0], -0.5), ([0, 2, 0], -0.5), ([0, 0, 2], 1.0)],
    }
}

/// u^p for p up to 2.
fn power(u: f64, p: u8) -> f64 {
    match p {
        0 => 1.0,
        1 => u,
        _ => u * u,
    }
}

/// Norm of x^a y^b z^c exp(-alpha r2) for powers up to 2.
fn norm(pow: [u8; 3], alpha: f64) -> f64 {
    let s = (2.0 * alpha / std::f64::consts::PI).sqrt();
    let mut v = s * s * s;
    for p in pow {
        v *= power(4.0 * alpha, p) / if p == 2 { 3.0 } else { 1.0 };
    }
    v.sqrt()
}

impl System {
    fn prims(&self, ao: usize) -> Vec<Prim> {
        let (a, sh, l, m) = self.basis.ao[ao];
        let p = basis::par(self.el[a]);
        let shell = (p.pqn[sh], l);
        let table = STO.iter().find(|s| s.0 == shell).map_or(&[][..], |s| s.1);
        let mut out = Vec::new();
        for (pow, f) in cartesian(l, m) {
            for &(e, c) in table {
                let alpha = e * p.slater[sh] * p.slater[sh];
                let c = f * c * norm(pow, alpha);
                out.push(Prim { pow, alpha, c });
            }
        }
        out
    }

    /// Valence density matrix of a converged state with `nel` electrons.
    pub fn density_matrix(&self, s: &Scf, nel: usize) -> DMatrix<f64> {
        let emo: Vec<f64> = s.emo_ev.iter().map(|e| e / basis::EV_PER_HARTREE).collect();
        self.density(&emo, &s.c, nel).0
    }

    /// Calls `f` at every (x, y) of the grid, row by row from the first y, with the index of the column, the functions that reach it and the values of
    /// every function along z (`g.n[2]` of them each). `xyz` is the geometry of the system in angstrom.
    fn columns(&self, xyz: &[[f64; 3]], g: &Grid, mut f: impl FnMut(usize, &[usize], &[f64])) {
        let (nao, [nx, ny, nz]) = (self.basis.ao.len(), g.n);
        // A gaussian is a function of x times one of y times one of z: three short tables each.
        let mut tab: Vec<(usize, [Vec<f64>; 3])> = Vec::new();
        for ao in 0..nao {
            let at = xyz[self.basis.ao[ao].0].map(|v| v * basis::ANGSTROM_TO_BOHR);
            for q in self.prims(ao) {
                let axis = |k: usize| -> Vec<f64> {
                    let f = if k == 0 { q.c } else { 1.0 };
                    let u = |i: usize| g.origin[k] + g.step * i as f64 - at[k];
                    let v = |u: f64| f * power(u, q.pow[k]) * fm::exp(-q.alpha * u * u);
                    (0..g.n[k]).map(|i| v(u(i))).collect()
                };
                tab.push((ao, [axis(0), axis(1), axis(2)]));
            }
        }
        let mut col = vec![0.0; nao * nz];
        let mut on = vec![false; nao];
        for at in 0..nx * ny {
            col.fill(0.0);
            on.fill(false);
            for (ao, [x, y, z]) in &tab {
                let c = x[at % nx] * y[at / nx];
                if c.abs() < NEGLIGIBLE {
                    continue;
                }
                on[*ao] = true;
                for (v, z) in col[ao * nz..(ao + 1) * nz].iter_mut().zip(z) {
                    *v += c * z;
                }
            }
            let ids: Vec<usize> = (0..nao).filter(|&m| on[m]).collect();
            f(at, &ids, &col);
        }
    }

    /// The densities `p` summed along z at every (x, y) of the grid, row by row from the first y; electrons per square bohr.
    pub fn project(&self, xyz: &[[f64; 3]], p: [&DMatrix<f64>; 2], g: &Grid) -> [Vec<f64>; 2] {
        let [nx, ny, nz] = g.n;
        let mut out = [vec![0.0; nx * ny], vec![0.0; nx * ny]];
        self.columns(xyz, g, |at, ids, col| {
            for (k, &m) in ids.iter().enumerate() {
                let a = &col[m * nz..(m + 1) * nz];
                for &q in &ids[k..] {
                    let b = &col[q * nz..(q + 1) * nz];
                    let s: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
                    let w = if q == m { g.step } else { 2.0 * g.step };
                    out[0][at] += w * s * p[0][(m, q)];
                    out[1][at] += w * s * p[1][(m, q)];
                }
            }
        });
        out
    }

    /// The densities `p` at every point of the grid, x fastest, then y, then z; electrons per cubic bohr. The caller bounds the number of points.
    pub fn sample(&self, xyz: &[[f64; 3]], p: [&DMatrix<f64>; 2], g: &Grid) -> [Vec<f64>; 2] {
        let [nx, ny, nz] = g.n;
        let mut out = [vec![0.0; nx * ny * nz], vec![0.0; nx * ny * nz]];
        // sum over q of p(m, q) times function q, along the column
        let mut part = [vec![0.0; nz], vec![0.0; nz]];
        self.columns(xyz, g, |at, ids, col| {
            for (k, &m) in ids.iter().enumerate() {
                part.iter_mut().for_each(|v| v.fill(0.0));
                for &q in &ids[k..] {
                    let b = &col[q * nz..(q + 1) * nz];
                    let w = if q == m { 1.0 } else { 2.0 };
                    for (part, p) in part.iter_mut().zip(p) {
                        let c = w * p[(m, q)];
                        part.iter_mut().zip(b).for_each(|(v, b)| *v += c * b);
                    }
                }
                let a = &col[m * nz..(m + 1) * nz];
                for (out, part) in out.iter_mut().zip(&part) {
                    for (iz, (a, v)) in a.iter().zip(part).enumerate() {
                        out[at + nx * ny * iz] += a * v;
                    }
                }
            }
        });
        out
    }
}

/// A gaussian below this at a column of the grid is left out.
const NEGLIGIBLE: f64 = 1e-6;

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;
