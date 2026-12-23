//! BFGS minimiser of the ETKDG 3D force field, `f64`.
//! Copied from sci-form `sci-form-ff` `forcefield/etkdg_3d/optimizer.rs` 3.3.0 (MIT, see LICENSE); only the maths calls differ (`fm`, see MZLAB-CHANGES.md).

use super::{etkdg_3d_energy_f64, etkdg_3d_gradient_f64};
use nalgebra::DMatrix;
use sci_form_ff::forcefield::etkdg_3d::Etkdg3DFF;

/// f64-precision version of etkdg_3d_energy.
/// All computation done in f64 to match RDKit's double-precision force field.
///
/// RDKit-style cubic/quadratic line search (Numerical Recipes 9.7) - f64 precision
pub(crate) fn rdkit_linear_search_f64(
    dim: usize,
    old_pt: &[f64],
    old_val: f64,
    grad: &[f64],
    dir: &mut [f64],
    new_pt: &mut [f64],
    mol: &sci_form_core::graph::Molecule,
    ff: &Etkdg3DFF,
    max_step: f64,
    n_atoms: usize,
) -> (f64, i32) {
    const FUNCTOL: f64 = 1e-4;
    const MOVETOL: f64 = 1e-7;
    const MAX_ITER: usize = 1000;

    let sum: f64 = dir.iter().map(|x| x * x).sum::<f64>().sqrt();
    if sum > max_step {
        let scale = max_step / sum;
        for d in dir.iter_mut() {
            *d *= scale;
        }
    }

    let slope: f64 = dir.iter().zip(grad.iter()).map(|(d, g)| d * g).sum();
    if slope >= 0.0 {
        new_pt.copy_from_slice(old_pt);
        return (old_val, -1);
    }

    let mut test = 0.0f64;
    for i in 0..dim {
        let temp = dir[i].abs() / old_pt[i].abs().max(1.0);
        if temp > test {
            test = temp;
        }
    }
    let lambda_min = MOVETOL / test.max(1e-30);

    let mut lambda = 1.0f64;
    let mut lambda2 = 0.0f64;
    let mut val2 = 0.0f64;

    for it in 0..MAX_ITER {
        if lambda < lambda_min {
            new_pt.copy_from_slice(old_pt);
            return (old_val, 1);
        }
        for i in 0..dim {
            new_pt[i] = old_pt[i] + lambda * dir[i];
        }
        let new_val = etkdg_3d_energy_f64(new_pt, n_atoms, mol, ff);

        if new_val - old_val <= FUNCTOL * lambda * slope {
            return (new_val, 0);
        }
        let tmp_lambda;
        if it == 0 {
            tmp_lambda = -slope / (2.0 * (new_val - old_val - slope));
        } else {
            let rhs1 = new_val - old_val - lambda * slope;
            let rhs2 = val2 - old_val - lambda2 * slope;
            let denom = lambda - lambda2;
            if denom.abs() < 1e-30 {
                tmp_lambda = 0.5 * lambda;
            } else {
                let a = (rhs1 / (lambda * lambda) - rhs2 / (lambda2 * lambda2)) / denom;
                let b = (-lambda2 * rhs1 / (lambda * lambda) + lambda * rhs2 / (lambda2 * lambda2))
                    / denom;
                if a.abs() < 1e-30 {
                    tmp_lambda = -slope / (2.0 * b);
                } else {
                    let disc = b * b - 3.0 * a * slope;
                    if disc < 0.0 {
                        tmp_lambda = 0.5 * lambda;
                    } else if b <= 0.0 {
                        tmp_lambda = (-b + disc.sqrt()) / (3.0 * a);
                    } else {
                        tmp_lambda = -slope / (b + disc.sqrt());
                    }
                }
            }
        };
        let tmp_lambda = tmp_lambda.min(0.5 * lambda);
        lambda2 = lambda;
        val2 = new_val;
        lambda = tmp_lambda.max(0.1 * lambda);
    }
    new_pt.copy_from_slice(old_pt);
    (old_val, -1)
}

/// Full BFGS minimization matching RDKit's BFGSOpt.h — f64 precision internals
pub fn minimize_etkdg_3d_bfgs(
    mol: &sci_form_core::graph::Molecule,
    initial_coords: &DMatrix<f64>,
    ff: &Etkdg3DFF,
    max_iter: usize,
    tol: f32,
) -> DMatrix<f64> {
    let n = mol.graph.node_count();
    let dim = n * 3;
    let tol = tol as f64;
    const MAXSTEP: f64 = 100.0;
    const EPS: f64 = 3e-8;
    const TOLX: f64 = 4.0 * EPS;

    let mut pos = vec![0.0f64; dim];
    for a in 0..n {
        pos[a * 3] = initial_coords[(a, 0)];
        pos[a * 3 + 1] = initial_coords[(a, 1)];
        pos[a * 3 + 2] = initial_coords[(a, 2)];
    }

    let to_mat_f64 = |p: &[f64]| -> DMatrix<f64> {
        let mut m = DMatrix::zeros(n, 3);
        for a in 0..n {
            m[(a, 0)] = p[a * 3];
            m[(a, 1)] = p[a * 3 + 1];
            m[(a, 2)] = p[a * 3 + 2];
        }
        m
    };

    // Get gradient as flat f64 vec with RDKit two-pass scaling
    let grad_flat_scaled = |p: &[f64]| -> (Vec<f64>, f64) {
        let mut g = etkdg_3d_gradient_f64(p, n, mol, ff);
        // RDKit's two-pass gradient scaling (ForceField.cpp calcGradient)
        let mut grad_scale = 0.1f64;
        let mut max_grad = -1e8f64;
        for v in g.iter_mut() {
            *v *= grad_scale;
            if v.abs() > max_grad {
                max_grad = v.abs();
            }
        }
        if max_grad > 10.0 {
            while max_grad * grad_scale > 10.0 {
                grad_scale *= 0.5;
            }
            for v in g.iter_mut() {
                *v *= grad_scale;
            }
        }
        (g, grad_scale)
    };

    let mut fp = etkdg_3d_energy_f64(&pos, n, mol, ff);
    let (mut grad, _gs) = grad_flat_scaled(&pos);

    let mut inv_hess = vec![0.0f64; dim * dim];
    for i in 0..dim {
        inv_hess[i * dim + i] = 1.0;
    }

    let mut xi = vec![0.0f64; dim];
    for i in 0..dim {
        xi[i] = -grad[i];
    }

    let sum_sq: f64 = pos.iter().map(|x| x * x).sum();
    let max_step = MAXSTEP * sum_sq.sqrt().max(dim as f64);

    let mut new_pt = vec![0.0f64; dim];
    let mut d_grad = vec![0.0f64; dim];
    let mut hess_d_grad = vec![0.0f64; dim];

    for _iter in 0..max_iter {
        let (func_val, status) = rdkit_linear_search_f64(
            dim,
            &pos,
            fp,
            &grad,
            &mut xi,
            &mut new_pt,
            mol,
            ff,
            max_step,
            n,
        );
        if status < 0 {
            // RDKit: CHECK_INVARIANT(status >= 0, "bad direction in linearSearch")
            // throws an exception, effectively aborting the optimization.
            break;
        }

        fp = func_val;

        let mut test = 0.0f64;
        for i in 0..dim {
            xi[i] = new_pt[i] - pos[i];
            pos[i] = new_pt[i];
            let temp = xi[i].abs() / pos[i].abs().max(1.0);
            if temp > test {
                test = temp;
            }
            d_grad[i] = grad[i];
        }
        if test < TOLX {
            break;
        }

        let (new_grad, grad_scale) = grad_flat_scaled(&pos);
        grad = new_grad;

        test = 0.0;
        let term = (func_val * grad_scale).max(1.0);
        for i in 0..dim {
            let temp = grad[i].abs() * pos[i].abs().max(1.0);
            if temp > test {
                test = temp;
            }
            d_grad[i] = grad[i] - d_grad[i];
        }
        test /= term;
        if test < tol {
            break;
        }

        let mut fac = 0.0f64;
        let mut fae = 0.0f64;
        let mut sum_dg = 0.0f64;
        let mut sum_xi = 0.0f64;
        for i in 0..dim {
            hess_d_grad[i] = 0.0;
            for j in 0..dim {
                hess_d_grad[i] += inv_hess[i * dim + j] * d_grad[j];
            }
            fac += d_grad[i] * xi[i];
            fae += d_grad[i] * hess_d_grad[i];
            sum_dg += d_grad[i] * d_grad[i];
            sum_xi += xi[i] * xi[i];
        }

        if fac > (EPS * sum_dg * sum_xi).sqrt() {
            fac = 1.0 / fac;
            let fad = 1.0 / fae;
            for i in 0..dim {
                d_grad[i] = fac * xi[i] - fad * hess_d_grad[i];
            }
            for i in 0..dim {
                let pxi = fac * xi[i];
                let hdgi = fad * hess_d_grad[i];
                let dgi = fae * d_grad[i];
                for j in i..dim {
                    inv_hess[i * dim + j] += pxi * xi[j] - hdgi * hess_d_grad[j] + dgi * d_grad[j];
                    inv_hess[j * dim + i] = inv_hess[i * dim + j];
                }
            }
        }

        for i in 0..dim {
            xi[i] = 0.0;
            for j in 0..dim {
                xi[i] -= inv_hess[i * dim + j] * grad[j];
            }
        }
    }

    to_mat_f64(&pos)
}
