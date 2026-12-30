//! Energy of the ETKDG 3D force field, `f64`.
//! Copied from sci-form `sci-form-ff` `forcefield/etkdg_3d/energy.rs` 3.3.0 (MIT, see LICENSE); only the maths calls differ (`fm`, see MZLAB-CHANGES.md).

use crate::fm;
use petgraph::visit::EdgeRef;
use sci_form_ff::forcefield::etkdg_3d::Etkdg3DFF;

/// f64-precision planarity check energy matching RDKit's construct3DImproperForceField.
/// Computes UFF inversion energy + SP angle constraint energy (k=10.0) in f64.
pub fn planarity_check_energy_f64(coords_flat: &[f64], _n: usize, ff: &Etkdg3DFF) -> f64 {
    let c = |atom: usize, d: usize| -> f64 { coords_flat[atom * 3 + d] };
    let mut energy = 0.0f64;

    // UFF Inversion contribs (same as etkdg_3d_energy_f64)
    for ic in &ff.inversion_contribs {
        let rji = [
            c(ic.at1, 0) - c(ic.at2, 0),
            c(ic.at1, 1) - c(ic.at2, 1),
            c(ic.at1, 2) - c(ic.at2, 2),
        ];
        let rjk = [
            c(ic.at3, 0) - c(ic.at2, 0),
            c(ic.at3, 1) - c(ic.at2, 1),
            c(ic.at3, 2) - c(ic.at2, 2),
        ];
        let rjl = [
            c(ic.at4, 0) - c(ic.at2, 0),
            c(ic.at4, 1) - c(ic.at2, 1),
            c(ic.at4, 2) - c(ic.at2, 2),
        ];
        let dji = (rji[0] * rji[0] + rji[1] * rji[1] + rji[2] * rji[2]).sqrt();
        let djk = (rjk[0] * rjk[0] + rjk[1] * rjk[1] + rjk[2] * rjk[2]).sqrt();
        let djl = (rjl[0] * rjl[0] + rjl[1] * rjl[1] + rjl[2] * rjl[2]).sqrt();
        if dji < 1e-8 || djk < 1e-8 || djl < 1e-8 {
            continue;
        }
        let nji = [rji[0] / dji, rji[1] / dji, rji[2] / dji];
        let njk = [rjk[0] / djk, rjk[1] / djk, rjk[2] / djk];
        let njl = [rjl[0] / djl, rjl[1] / djl, rjl[2] / djl];
        let nx = -nji[1] * njk[2] + nji[2] * njk[1];
        let ny = -nji[2] * njk[0] + nji[0] * njk[2];
        let nz = -nji[0] * njk[1] + nji[1] * njk[0];
        let nl = (nx * nx + ny * ny + nz * nz).sqrt();
        if nl < 1e-8 {
            continue;
        }
        let cos_y = ((nx * njl[0] + ny * njl[1] + nz * njl[2]) / nl).clamp(-1.0, 1.0);
        let sin_y_sq = (1.0 - cos_y * cos_y).max(0.0);
        let sin_y = sin_y_sq.sqrt();
        let cos_2w = 2.0 * sin_y * sin_y - 1.0;
        energy += ic.force_constant * (ic.c0 + ic.c1 * sin_y + ic.c2 * cos_2w);
    }

    // SP angle constraints with force_k=10.0 (matching RDKit's planarity check FF)
    for ac in &ff.angle_constraints {
        let r1x = c(ac.i, 0) - c(ac.j, 0);
        let r1y = c(ac.i, 1) - c(ac.j, 1);
        let r1z = c(ac.i, 2) - c(ac.j, 2);
        let r2x = c(ac.k, 0) - c(ac.j, 0);
        let r2y = c(ac.k, 1) - c(ac.j, 1);
        let r2z = c(ac.k, 2) - c(ac.j, 2);
        let l1 = (r1x * r1x + r1y * r1y + r1z * r1z).sqrt();
        let l2 = (r2x * r2x + r2y * r2y + r2z * r2z).sqrt();
        if l1 < 1e-8 || l2 < 1e-8 {
            continue;
        }
        let cos_theta = ((r1x * r2x + r1y * r2y + r1z * r2z) / (l1 * l2)).clamp(-1.0, 1.0);
        let theta_deg = fm::acos(cos_theta) * 180.0 / std::f64::consts::PI;
        let angle_term = if theta_deg < ac.min_deg {
            theta_deg - ac.min_deg
        } else if theta_deg > ac.max_deg {
            theta_deg - ac.max_deg
        } else {
            0.0
        };
        energy += 10.0 * angle_term * angle_term;
    }

    energy
}

/// f64-precision version of etkdg_3d_energy.
/// All computation done in f64 to match RDKit's double-precision force field.
pub fn etkdg_3d_energy_f64(
    coords: &[f64],
    n: usize,
    mol: &sci_form_core::graph::Molecule,
    ff: &Etkdg3DFF,
) -> f64 {
    let c = |atom: usize, d: usize| -> f64 { coords[atom * 3 + d] };
    let mut energy = 0.0f64;

    // === RDKit accumulation order: torsions → inversions → dist_12 → angles → dist_13 → dist_long ===

    // Pre-computed M6 torsion contributions (contribs[0])
    for tc in &ff.torsion_contribs {
        let r1 = [
            c(tc.i, 0) - c(tc.j, 0),
            c(tc.i, 1) - c(tc.j, 1),
            c(tc.i, 2) - c(tc.j, 2),
        ];
        let r2 = [
            c(tc.k, 0) - c(tc.j, 0),
            c(tc.k, 1) - c(tc.j, 1),
            c(tc.k, 2) - c(tc.j, 2),
        ];
        let r3 = [
            c(tc.j, 0) - c(tc.k, 0),
            c(tc.j, 1) - c(tc.k, 1),
            c(tc.j, 2) - c(tc.k, 2),
        ];
        let r4 = [
            c(tc.l, 0) - c(tc.k, 0),
            c(tc.l, 1) - c(tc.k, 1),
            c(tc.l, 2) - c(tc.k, 2),
        ];
        let t1 = [
            r1[1] * r2[2] - r1[2] * r2[1],
            r1[2] * r2[0] - r1[0] * r2[2],
            r1[0] * r2[1] - r1[1] * r2[0],
        ];
        let t2 = [
            r3[1] * r4[2] - r3[2] * r4[1],
            r3[2] * r4[0] - r3[0] * r4[2],
            r3[0] * r4[1] - r3[1] * r4[0],
        ];
        let d1 = (t1[0] * t1[0] + t1[1] * t1[1] + t1[2] * t1[2]).sqrt();
        let d2 = (t2[0] * t2[0] + t2[1] * t2[1] + t2[2] * t2[2]).sqrt();
        if d1 < 1e-10 || d2 < 1e-10 {
            continue;
        }
        let n1 = [t1[0] / d1, t1[1] / d1, t1[2] / d1];
        let n2 = [t2[0] / d2, t2[1] / d2, t2[2] / d2];
        let cos_phi = (n1[0] * n2[0] + n1[1] * n2[1] + n1[2] * n2[2]).clamp(-1.0, 1.0);
        let cp2 = cos_phi * cos_phi;
        let cp3 = cos_phi * cp2;
        let cp4 = cos_phi * cp3;
        let cp5 = cos_phi * cp4;
        let cp6 = cos_phi * cp5;
        let cos2 = 2.0 * cp2 - 1.0;
        let cos3 = 4.0 * cp3 - 3.0 * cos_phi;
        let cos4 = 8.0 * cp4 - 8.0 * cp2 + 1.0;
        let cos5 = 16.0 * cp5 - 20.0 * cp3 + 5.0 * cos_phi;
        let cos6 = 32.0 * cp6 - 48.0 * cp4 + 18.0 * cp2 - 1.0;
        let v = &tc.v;
        let s = &tc.signs;
        energy += v[0] * (1.0 + s[0] * cos_phi);
        energy += v[1] * (1.0 + s[1] * cos2);
        energy += v[2] * (1.0 + s[2] * cos3);
        energy += v[3] * (1.0 + s[3] * cos4);
        energy += v[4] * (1.0 + s[4] * cos5);
        energy += v[5] * (1.0 + s[5] * cos6);
    }

    // UFF Inversion contribs (contribs[1])
    for ic in &ff.inversion_contribs {
        let p1 = [c(ic.at1, 0), c(ic.at1, 1), c(ic.at1, 2)];
        let p2 = [c(ic.at2, 0), c(ic.at2, 1), c(ic.at2, 2)];
        let p3 = [c(ic.at3, 0), c(ic.at3, 1), c(ic.at3, 2)];
        let p4 = [c(ic.at4, 0), c(ic.at4, 1), c(ic.at4, 2)];
        let rji = [p1[0] - p2[0], p1[1] - p2[1], p1[2] - p2[2]];
        let rjk = [p3[0] - p2[0], p3[1] - p2[1], p3[2] - p2[2]];
        let rjl = [p4[0] - p2[0], p4[1] - p2[1], p4[2] - p2[2]];
        let dji = (rji[0] * rji[0] + rji[1] * rji[1] + rji[2] * rji[2]).sqrt();
        let djk = (rjk[0] * rjk[0] + rjk[1] * rjk[1] + rjk[2] * rjk[2]).sqrt();
        let djl = (rjl[0] * rjl[0] + rjl[1] * rjl[1] + rjl[2] * rjl[2]).sqrt();
        if dji < 1e-8 || djk < 1e-8 || djl < 1e-8 {
            continue;
        }
        let nji = [rji[0] / dji, rji[1] / dji, rji[2] / dji];
        let njk = [rjk[0] / djk, rjk[1] / djk, rjk[2] / djk];
        let njl = [rjl[0] / djl, rjl[1] / djl, rjl[2] / djl];
        let nx = -nji[1] * njk[2] + nji[2] * njk[1];
        let ny = -nji[2] * njk[0] + nji[0] * njk[2];
        let nz = -nji[0] * njk[1] + nji[1] * njk[0];
        let nl = (nx * nx + ny * ny + nz * nz).sqrt();
        if nl < 1e-8 {
            continue;
        }
        let cos_y = ((nx * njl[0] + ny * njl[1] + nz * njl[2]) / nl).clamp(-1.0, 1.0);
        let sin_y_sq = (1.0 - cos_y * cos_y).max(0.0);
        let sin_y = sin_y_sq.sqrt();
        let cos_2w = 2.0 * sin_y * sin_y - 1.0;
        let k = ic.force_constant;
        let c0 = ic.c0;
        let c1 = ic.c1;
        let c2 = ic.c2;
        energy += k * (c0 + c1 * sin_y + c2 * cos_2w);
    }

    // 1-2 distance constraints (contribs[2])
    for dc in &ff.dist_12 {
        let dx = c(dc.i, 0) - c(dc.j, 0);
        let dy = c(dc.i, 1) - c(dc.j, 1);
        let dz = c(dc.i, 2) - c(dc.j, 2);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < dc.min_len * dc.min_len {
            let d = d2.sqrt();
            let diff = dc.min_len - d;
            energy += 0.5 * dc.k * diff * diff;
        } else if d2 > dc.max_len * dc.max_len {
            let d = d2.sqrt();
            let diff = d - dc.max_len;
            energy += 0.5 * dc.k * diff * diff;
        }
    }

    // Angle constraints (contribs[3])
    for ac in &ff.angle_constraints {
        let r1x = c(ac.i, 0) - c(ac.j, 0);
        let r1y = c(ac.i, 1) - c(ac.j, 1);
        let r1z = c(ac.i, 2) - c(ac.j, 2);
        let r2x = c(ac.k, 0) - c(ac.j, 0);
        let r2y = c(ac.k, 1) - c(ac.j, 1);
        let r2z = c(ac.k, 2) - c(ac.j, 2);
        let l1 = (r1x * r1x + r1y * r1y + r1z * r1z).sqrt();
        let l2 = (r2x * r2x + r2y * r2y + r2z * r2z).sqrt();
        if l1 < 1e-8 || l2 < 1e-8 {
            continue;
        }
        let cos_theta = ((r1x * r2x + r1y * r2y + r1z * r2z) / (l1 * l2)).clamp(-1.0, 1.0);
        let theta_deg = fm::acos(cos_theta) * 180.0 / std::f64::consts::PI;
        let angle_term = if theta_deg < ac.min_deg {
            theta_deg - ac.min_deg
        } else if theta_deg > ac.max_deg {
            theta_deg - ac.max_deg
        } else {
            0.0
        };
        energy += ac.force_k * angle_term * angle_term;
    }

    // 1-3 distance constraints (contribs[4])
    for dc in &ff.dist_13 {
        let dx = c(dc.i, 0) - c(dc.j, 0);
        let dy = c(dc.i, 1) - c(dc.j, 1);
        let dz = c(dc.i, 2) - c(dc.j, 2);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < dc.min_len * dc.min_len {
            let d = d2.sqrt();
            let diff = dc.min_len - d;
            energy += 0.5 * dc.k * diff * diff;
        } else if d2 > dc.max_len * dc.max_len {
            let d = d2.sqrt();
            let diff = d - dc.max_len;
            energy += 0.5 * dc.k * diff * diff;
        }
    }

    // Long-range distance constraints (contribs[5])
    for dc in &ff.dist_long {
        let dx = c(dc.i, 0) - c(dc.j, 0);
        let dy = c(dc.i, 1) - c(dc.j, 1);
        let dz = c(dc.i, 2) - c(dc.j, 2);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < dc.min_len * dc.min_len {
            let d = d2.sqrt();
            let diff = dc.min_len - d;
            energy += 0.5 * dc.k * diff * diff;
        } else if d2 > dc.max_len * dc.max_len {
            let d = d2.sqrt();
            let diff = d - dc.max_len;
            energy += 0.5 * dc.k * diff * diff;
        }
    }

    // UFF-style torsions (usually inactive: torsion_k_omega=0)
    if ff.torsion_k_omega.abs() > 1e-8 && n >= 4 {
        let tk = ff.torsion_k_omega;
        for edge in mol.graph.edge_references() {
            let u = edge.source();
            let v = edge.target();
            let hyb_u = mol.graph[u].hybridization;
            let hyb_v = mol.graph[v].hybridization;
            if hyb_u == sci_form_core::graph::Hybridization::SP
                || hyb_v == sci_form_core::graph::Hybridization::SP
            {
                continue;
            }
            let (n_fold, gamma, weight) =
                sci_form_ff::forcefield::energy::torsion_params(hyb_u, hyb_v);
            let nf = n_fold as f64;
            let gm = gamma as f64;
            let wt = weight as f64;
            let neighbors_u: Vec<_> = mol.graph.neighbors(u).filter(|&x| x != v).collect();
            let neighbors_v: Vec<_> = mol.graph.neighbors(v).filter(|&x| x != u).collect();
            for &nu in &neighbors_u {
                for &nv in &neighbors_v {
                    let b1 = [
                        c(u.index(), 0) - c(nu.index(), 0),
                        c(u.index(), 1) - c(nu.index(), 1),
                        c(u.index(), 2) - c(nu.index(), 2),
                    ];
                    let b2 = [
                        c(v.index(), 0) - c(u.index(), 0),
                        c(v.index(), 1) - c(u.index(), 1),
                        c(v.index(), 2) - c(u.index(), 2),
                    ];
                    let b3 = [
                        c(nv.index(), 0) - c(v.index(), 0),
                        c(nv.index(), 1) - c(v.index(), 1),
                        c(nv.index(), 2) - c(v.index(), 2),
                    ];
                    let nn1 = [
                        b1[1] * b2[2] - b1[2] * b2[1],
                        b1[2] * b2[0] - b1[0] * b2[2],
                        b1[0] * b2[1] - b1[1] * b2[0],
                    ];
                    let nn2 = [
                        b2[1] * b3[2] - b2[2] * b3[1],
                        b2[2] * b3[0] - b2[0] * b3[2],
                        b2[0] * b3[1] - b2[1] * b3[0],
                    ];
                    let nn1_l = (nn1[0] * nn1[0] + nn1[1] * nn1[1] + nn1[2] * nn1[2]).sqrt();
                    let nn2_l = (nn2[0] * nn2[0] + nn2[1] * nn2[1] + nn2[2] * nn2[2]).sqrt();
                    if nn1_l < 1e-8 || nn2_l < 1e-8 {
                        continue;
                    }
                    let nn1n = [nn1[0] / nn1_l, nn1[1] / nn1_l, nn1[2] / nn1_l];
                    let nn2n = [nn2[0] / nn2_l, nn2[1] / nn2_l, nn2[2] / nn2_l];
                    let b2_l = (b2[0] * b2[0] + b2[1] * b2[1] + b2[2] * b2[2]).sqrt();
                    if b2_l < 1e-8 {
                        continue;
                    }
                    let b2n = [b2[0] / b2_l, b2[1] / b2_l, b2[2] / b2_l];
                    let m1 = [
                        nn1n[1] * b2n[2] - nn1n[2] * b2n[1],
                        nn1n[2] * b2n[0] - nn1n[0] * b2n[2],
                        nn1n[0] * b2n[1] - nn1n[1] * b2n[0],
                    ];
                    let x = nn1n[0] * nn2n[0] + nn1n[1] * nn2n[1] + nn1n[2] * nn2n[2];
                    let y = m1[0] * nn2n[0] + m1[1] * nn2n[1] + m1[2] * nn2n[2];
                    let phi = fm::atan2(y, x);
                    energy += tk * wt * (1.0 + fm::cos(nf * phi - gm));
                }
            }
        }
    }

    energy
}
