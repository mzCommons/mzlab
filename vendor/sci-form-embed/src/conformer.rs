//! ETKDG conformer of a molecule (`generate_3d_conformer`).
//! Copied from sci-form `sci-form-conformer` `conformer.rs` 3.3.0 (MIT, see LICENSE); only the maths calls differ (`fm`, see MZLAB-CHANGES.md).

use crate::bounds::calculate_bounds_matrix_opts;
use crate::etkdg::{etkdg_3d_energy_f64, minimize_etkdg_3d_bfgs, planarity_check_energy_f64};
use crate::fm;
use nalgebra::DMatrix;
use sci_form_conformer::conformer::compute_total_bounds_energy_f64;
use sci_form_core::distgeom::{
    check_chiral_centers, check_double_bond_geometry, check_tetrahedral_centers,
    compute_initial_coords_rdkit, identify_chiral_sets, identify_tetrahedral_centers,
    pick_rdkit_distances, triangle_smooth_tol, MinstdRand, MAX_MINIMIZED_E_PER_ATOM,
};
use sci_form_core::graph::Molecule;
use sci_form_ff::forcefield::bounds_ff::minimize_bfgs_rdkit;
use sci_form_ff::forcefield::etkdg_3d::{build_etkdg_3d_ff_with_torsions, M6TorsionContrib};

const BASIN_THRESH: f32 = 5.0;
const FORCE_TOL: f32 = 1e-3;
const PLANARITY_TOLERANCE: f32 = 1.0;
const ERROR_TOL: f64 = 1e-5; // RDKit's ERROR_TOL for energy pre-check

fn build_trivial_conformer(bounds: &DMatrix<f64>) -> DMatrix<f32> {
    let n = bounds.nrows();
    let mut coords = DMatrix::from_element(n, 3, 0.0f32);

    if n == 2 {
        let lower = bounds[(1, 0)].max(0.0);
        let upper = bounds[(0, 1)].max(lower);
        let distance = if upper > 0.0 {
            if lower > 0.0 {
                0.5 * (lower + upper)
            } else {
                upper
            }
        } else if lower > 0.0 {
            lower
        } else {
            1.0
        } as f32;
        let half_distance = 0.5 * distance;
        coords[(0, 0)] = -half_distance;
        coords[(1, 0)] = half_distance;
    }

    coords
}

/// Fold the high 32 bits of a 64-bit seed into the 32-bit RNG seed.
///
/// The distance-geometry RNG is `MinstdRand`, which takes a `u32`. Seeds below
/// `2^32` are unchanged; seeds that differ only above 32 bits now produce
/// different conformers instead of aliasing to the same stream.
fn embed_seed32(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}

/// Generate a 3D conformer for an already-parsed `Molecule`.
///
/// Implements RDKit's embedPoints() retry-on-failure loop.
/// Returns the first valid 3D conformer, or an error if all attempts fail.
pub fn generate_3d_conformer(mol: &Molecule, seed: u64) -> Result<DMatrix<f32>, String> {
    let csd_torsions = sci_form_conformer::smarts::match_experimental_torsions(mol);
    generate_3d_conformer_with_torsions(mol, seed, &csd_torsions)
}

/// Generate a 3D conformer with optional CSD torsion overrides.
///
/// If `csd_torsions` is non-empty, they replace the default torsion terms
/// in the 3D force field, providing much better torsion angle quality.
pub fn generate_3d_conformer_with_torsions(
    mol: &Molecule,
    seed: u64,
    csd_torsions: &[M6TorsionContrib],
) -> Result<DMatrix<f32>, String> {
    let n = mol.graph.node_count();
    if n == 0 {
        return Err("Empty molecule".to_string());
    }

    // RDKit-style two-pass bounds: try with set15 + strict smoothing,
    // fall back to no set15 if triangle smoothing fails.
    let bounds = {
        let raw = calculate_bounds_matrix_opts(mol, true);
        let mut b = raw;
        if triangle_smooth_tol(&mut b, 0.0) {
            b
        } else {
            let raw2 = calculate_bounds_matrix_opts(mol, false);
            let mut b2 = raw2.clone();
            if triangle_smooth_tol(&mut b2, 0.0) {
                b2
            } else {
                let mut b3 = raw2;
                triangle_smooth_tol(&mut b3, 0.05);
                b3
            }
        }
    };

    if n <= 2 {
        return Ok(build_trivial_conformer(&bounds));
    }

    let chiral_sets = identify_chiral_sets(mol);
    let tetrahedral_centers = identify_tetrahedral_centers(mol);

    let max_iterations = 10 * n;
    let mut rng = MinstdRand::new(embed_seed32(seed));

    // RDKit: 4D embedding only when chiral centers (CW/CCW) are present
    // Otherwise 3D embedding (no 4th dimension overhead)
    let use_4d = !chiral_sets.is_empty();
    let embed_dim = if use_4d { 4 } else { 3 };

    // Track consecutive embedding failures for random coord fallback
    // For large molecules (100+ atoms), eigendecomposition is O(N³) and fails more often,
    // so we switch to random coords sooner. For small molecules, we allow more eigen attempts.
    let mut consecutive_embed_fails = 0u32;
    let embed_fail_threshold = if n > 100 {
        (n as u32 / 8).max(10)
    } else {
        (n as u32 / 4).max(20)
    };
    let mut random_coord_attempts = 0u32;
    let max_random_coord_attempts = if n > 100 { 80u32 } else { 150u32 };
    // Scale BFGS restart limit: large molecules converge with fewer restarts
    let bfgs_restart_limit = if n > 100 { 20 } else { 50 };

    // Track energy-check failures for progressive relaxation
    let mut energy_check_failures = 0u32;
    // After 30% of iterations fail at the energy check, relax from 0.05 to 0.125
    let energy_relax_threshold = (max_iterations as f64 * 0.3) as u32;

    for _iter in 0..max_iterations {
        // Log attempt number if requested (works in both lib and integration tests)
        let _log_attempts = std::env::var("LOG_ATTEMPTS").is_ok();

        // Step 1: Generate initial coords
        let use_random_coords = consecutive_embed_fails >= embed_fail_threshold
            && random_coord_attempts < max_random_coord_attempts;
        let (mut coords, basin_thresh) = if use_random_coords {
            random_coord_attempts += 1;
            // Random coordinate fallback: RDKit uses boxSizeMult * cube_root(N)
            let box_size = 2.0 * fm::cbrt(n as f64).max(2.5);
            let mut c = DMatrix::from_element(n, embed_dim, 0.0f64);
            for i in 0..n {
                for d in 0..embed_dim {
                    c[(i, d)] = box_size * (rng.next_double() - 0.5);
                }
            }
            // RDKit disables basin threshold for random coords
            (c, 1e8f64)
        } else {
            let dists = pick_rdkit_distances(&mut rng, &bounds);
            let coords_opt = compute_initial_coords_rdkit(&mut rng, &dists, embed_dim);
            match coords_opt {
                Some(c) => {
                    consecutive_embed_fails = 0;
                    (c, BASIN_THRESH as f64)
                }
                None => {
                    consecutive_embed_fails += 1;
                    // If we've exhausted random coord attempts and still failing, give up
                    if random_coord_attempts >= max_random_coord_attempts {
                        break;
                    }
                    if _log_attempts && consecutive_embed_fails == embed_fail_threshold {
                        eprintln!(
                            "  attempt {} → switching to random coords after {} failures",
                            _iter, embed_fail_threshold
                        );
                    } else if _log_attempts {
                        eprintln!("  attempt {} → embedding failed", _iter);
                    }
                    continue;
                }
            }
        };

        // Step 2: First minimization (bounds FF with chiral_w=1.0, 4d_w=0.1)
        // RDKit: while(needMore) { needMore = field->minimize(400, forceTol); }
        // Safety limit: max 50 restarts to prevent infinite loops (RDKit typically needs < 10)
        {
            let bt = basin_thresh as f32;
            let initial_energy =
                compute_total_bounds_energy_f64(&coords, &bounds, &chiral_sets, bt, 0.1, 1.0);
            if initial_energy > ERROR_TOL {
                let mut need_more = 1;
                let mut restarts = 0;
                while need_more != 0 && restarts < bfgs_restart_limit {
                    need_more = minimize_bfgs_rdkit(
                        &mut coords,
                        &bounds,
                        &chiral_sets,
                        400,
                        FORCE_TOL as f64,
                        bt,
                        0.1,
                        1.0,
                    );
                    restarts += 1;
                }
            }
        }

        // Step 3: Energy per atom check with progressive relaxation
        // For difficult molecules (complex polycyclic), relax energy threshold after many failures
        let bt = basin_thresh as f32;
        let energy = compute_total_bounds_energy_f64(&coords, &bounds, &chiral_sets, bt, 0.1, 1.0);
        let effective_e_thresh = if energy_check_failures >= energy_relax_threshold {
            MAX_MINIMIZED_E_PER_ATOM as f64 * 2.5 // 0.125 — still rejects truly bad conformers
        } else {
            MAX_MINIMIZED_E_PER_ATOM as f64
        };
        if energy / n as f64 >= effective_e_thresh {
            energy_check_failures += 1;
            if _log_attempts {
                eprintln!(
                    "  attempt {} → energy check failed: {:.6}/atom",
                    _iter,
                    energy / n as f64
                );
            }
            continue;
        }

        // Step 4: Check tetrahedral centers (f64 coords matching RDKit's Point3D)
        if !check_tetrahedral_centers(&coords, &tetrahedral_centers) {
            if _log_attempts {
                eprintln!("  attempt {} → tetrahedral check failed", _iter);
            }
            continue;
        }

        // Step 5: Check chiral center volumes (f64 coords)
        if !chiral_sets.is_empty() && !check_chiral_centers(&coords, &chiral_sets) {
            if _log_attempts {
                eprintln!("  attempt {} → chiral check failed", _iter);
            }
            continue;
        }

        // Step 6: Second minimization (chiral_w=0.2, 4d_w=1.0) — only if 4D embedding
        // RDKit: while(needMore) { needMore = field2->minimize(200, forceTol); }
        if use_4d {
            let energy2 =
                compute_total_bounds_energy_f64(&coords, &bounds, &chiral_sets, bt, 1.0, 0.2);
            if energy2 > ERROR_TOL {
                let mut need_more = 1;
                let mut restarts = 0;
                while need_more != 0 && restarts < bfgs_restart_limit {
                    need_more = minimize_bfgs_rdkit(
                        &mut coords,
                        &bounds,
                        &chiral_sets,
                        200,
                        FORCE_TOL as f64,
                        bt,
                        1.0,
                        0.2,
                    );
                    restarts += 1;
                }
            }
        }

        // Step 7: Drop to 3D (no-op for 3D embedding)
        let mut coords3d = coords.columns(0, 3).into_owned();
        break_allene_coplanarity(mol, &mut coords3d);

        // Step 8: ETKDG 3D FF minimization — single pass of 300 iterations (matching RDKit)
        // Build FF using f64 coords for distance computation (matching RDKit's Point3D)
        let ff = build_etkdg_3d_ff_with_torsions(mol, &coords3d, &bounds, csd_torsions);
        // RDKit: only minimize if energy > ERROR_TOL
        let e3d = etkdg_3d_energy_f64(
            &{
                let n = mol.graph.node_count();
                let mut flat = vec![0.0f64; n * 3];
                for a in 0..n {
                    flat[a * 3] = coords3d[(a, 0)];
                    flat[a * 3 + 1] = coords3d[(a, 1)];
                    flat[a * 3 + 2] = coords3d[(a, 2)];
                }
                flat
            },
            mol.graph.node_count(),
            mol,
            &ff,
        );
        let refined = if e3d > ERROR_TOL {
            minimize_etkdg_3d_bfgs(mol, &coords3d, &ff, 300, FORCE_TOL)
        } else {
            coords3d
        };

        // Step 9: Planarity check — matching RDKit's construct3DImproperForceField
        // Uses UFF inversion energy + SP angle constraint energy (k=10.0) in f64
        {
            let n_improper_atoms = ff.inversion_contribs.len() / 3;
            let flat_f64: Vec<f64> = {
                let nr = refined.nrows();
                let mut flat = vec![0.0f64; nr * 3];
                for a in 0..nr {
                    flat[a * 3] = refined[(a, 0)];
                    flat[a * 3 + 1] = refined[(a, 1)];
                    flat[a * 3 + 2] = refined[(a, 2)];
                }
                flat
            };
            let planarity_energy = planarity_check_energy_f64(&flat_f64, n, &ff);
            if planarity_energy > n_improper_atoms as f64 * PLANARITY_TOLERANCE as f64 {
                if _log_attempts {
                    eprintln!(
                        "  attempt {} → planarity check failed (energy={:.4} > threshold={:.4})",
                        _iter,
                        planarity_energy,
                        n_improper_atoms as f64 * PLANARITY_TOLERANCE as f64
                    );
                }
                continue;
            }
        }

        // Step 10: Double bond geometry check (f64 coords)
        if !check_double_bond_geometry(mol, &refined) {
            if _log_attempts {
                eprintln!("  attempt {} → double bond check failed", _iter);
            }
            continue;
        }

        if _log_attempts {
            eprintln!("  attempt {} → SUCCESS", _iter);
        }

        // Global quasi-planar embeddings (2D) are perturbed out of the plane
        // and re-minimised so downstream 3D consumers get a real conformer.
        let mut refined = refined;
        if sci_form_core::distgeom::validation::perturb_if_planar(&mut refined, &mut rng) {
            refined = minimize_etkdg_3d_bfgs(mol, &refined, &ff, 200, FORCE_TOL);
        }
        let refined_f32 = refined.map(|v| v as f32);
        return Ok(refined_f32);
    }

    Err(format!(
        "Failed to generate valid conformer after {} iterations",
        max_iterations
    ))
}

/// Perturb coplanar allene terminal groups away from the `phi = 0°/180°` saddle
/// point so the `V2*(1 + cos(2*phi))` term relaxes cleanly to `±90°`.
fn break_allene_coplanarity(mol: &Molecule, coords: &mut DMatrix<f64>) {
    let n = mol.graph.node_count();
    for center in 0..n {
        let nc = petgraph::graph::NodeIndex::new(center);
        if mol.graph[nc].hybridization != sci_form_core::graph::Hybridization::SP {
            continue;
        }
        let nbs: Vec<_> = mol.graph.neighbors(nc).collect();
        if nbs.len() != 2 {
            continue;
        }
        let (na, nb) = (nbs[0], nbs[1]);
        let is_double = |u, v| {
            mol.graph
                .find_edge(u, v)
                .is_some_and(|e| mol.graph[e].order == sci_form_core::graph::BondOrder::Double)
        };
        if !is_double(nc, na) || !is_double(nc, nb) {
            continue;
        }
        if mol.graph[na].hybridization != sci_form_core::graph::Hybridization::SP2
            || mol.graph[nb].hybridization != sci_form_core::graph::Hybridization::SP2
        {
            continue;
        }
        let nbs_a: Vec<_> = mol.graph.neighbors(na).filter(|&x| x != nc).collect();
        let nbs_b: Vec<_> = mol.graph.neighbors(nb).filter(|&x| x != nc).collect();
        if nbs_a.is_empty() || nbs_b.is_empty() {
            continue;
        }
        let row = |idx: usize| {
            nalgebra::Vector3::new(coords[(idx, 0)], coords[(idx, 1)], coords[(idx, 2)])
        };
        let pa = row(na.index());
        let pb = row(nb.index());
        let axis = pb - pa;
        let axis_norm = axis.norm();
        if axis_norm < 1e-6 {
            continue;
        }
        let u = axis / axis_norm;
        let v1 = row(nbs_a[0].index()) - pa;
        let v2 = row(nbs_b[0].index()) - pb;
        let p1 = v1 - u * v1.dot(&u);
        let p2 = v2 - u * v2.dot(&u);
        let n1 = p1.norm();
        let n2 = p2.norm();
        if n1 < 1e-6 || n2 < 1e-6 {
            continue;
        }
        let cos_phi = (p1.dot(&p2) / (n1 * n2)).clamp(-1.0, 1.0);
        if cos_phi.abs() > 0.7 {
            let angle = std::f64::consts::FRAC_PI_4;
            let (sin_a, cos_a) = (fm::sin(angle), fm::cos(angle));
            for &sub in &nbs_b {
                let idx = sub.index();
                let r =
                    nalgebra::Vector3::new(coords[(idx, 0)], coords[(idx, 1)], coords[(idx, 2)])
                        - pb;
                let rot = r * cos_a + u.cross(&r) * sin_a + u * u.dot(&r) * (1.0 - cos_a);
                let p_new = pb + rot;
                coords[(idx, 0)] = p_new.x;
                coords[(idx, 1)] = p_new.y;
                coords[(idx, 2)] = p_new.z;
            }
        }
    }
}
