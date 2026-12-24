//! Fallback when GFN2-xTB does not converge: extended Hückel theory (Hoffmann 1963, doi:10.1063/1.1734456) with the basis, overlap and
//! Hamiltonian of sci-form (`sci_form_qm::eht`; MIT, see LICENSE-sci-form): f(−) = Mulliken population of the HOMO per atom, f(+) =
//! population of the LUMO; no charges and no f(0). `solve_eht` of sci-form gives the same bits, but it brings the support notes of the
//! whole periodic table (13 KB of .wasm) and `xtb::System::new` has already refused every element outside them.

use crate::fukui::Fukui;
use mzlab_core::error::{Error, Result};
use nalgebra::DMatrix;
use sci_form_qm::eht::{basis::AtomicOrbital, solver::atom_valence_electrons};

/// Fixed note of the fallback.
pub const NOTE: &str = "EHT fallback (GFN2-xTB did not converge): f(−) is the HOMO population per atom and f(+) the LUMO population; no charges, no f(0); validated on 8 of 10 sites (nitrobenzene and paracetamol wrong).";

/// Fukui values and (HOMO, LUMO) in eV.
pub fn fukui(el: &[u8], xyz: &[[f64; 3]]) -> Result<(Fukui, f64, f64)> {
    let basis = sci_form_qm::eht::basis::build_basis(el, xyz);
    let electrons: usize = el.iter().map(|&z| atom_valence_electrons(z)).sum();
    // the last occupied orbital, singly occupied when the electrons are odd
    let homo = electrons.div_ceil(2).wrapping_sub(1);
    if homo >= basis.len() || el.iter().any(|&z| atom_valence_electrons(z) == 0) {
        return Err(Error::new("error.chem.scc").with("reason", "EHT"));
    }
    let lumo = (homo + 1).min(basis.len() - 1);
    let s = sci_form_qm::eht::overlap::build_overlap_matrix(&basis);
    let h = sci_form_qm::eht::hamiltonian::build_hamiltonian(&basis, &s, None);
    let (energies, c) = sci_form_qm::eht::solver::solve_generalized_eigenproblem(&h, &s);
    let n = el.len();
    Ok((
        Fukui {
            q: vec![None; n],
            f_plus: population(&basis, &s, &c, lumo, n),
            f_zero: vec![None; n],
            f_minus: population(&basis, &s, &c, homo, n),
        },
        energies[homo],
        energies[lumo],
    ))
}

/// Mulliken population of one orbital on each atom, sum 1.
fn population(
    basis: &[AtomicOrbital],
    s: &DMatrix<f64>,
    c: &DMatrix<f64>,
    mo: usize,
    atoms: usize,
) -> Vec<f64> {
    let mut p = vec![0.0; atoms];
    for (mu, orbital) in basis.iter().enumerate() {
        let mut gross = 0.0;
        for nu in 0..basis.len() {
            gross += c[(mu, mo)] * s[(mu, nu)] * c[(nu, mo)];
        }
        p[orbital.atom_index] += gross;
    }
    let total: f64 = p.iter().sum();
    if total.abs() > 1e-12 {
        for v in &mut p {
            *v /= total;
        }
    }
    p
}
