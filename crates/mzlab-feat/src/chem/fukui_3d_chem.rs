//! Chemistry gate of the Fukui 3D input: a supported element set, a hydrogen count that makes every atom a neutral closed-shell valence (so no
//! zwitterion or wrong protonation is solved by mistake), and stereo that the coordinates really fix. It refuses; it never repairs.

use super::fukui_3d::Error;
use mzlab_mol::{Mol, Site};

/// Elements the check accepts: H, C, N, O, F, Si, P, S, Cl, Br, I.
const SUPPORTED: [u8; 11] = [1, 6, 7, 8, 9, 14, 15, 16, 17, 35, 53];
/// A centre whose first three neighbour unit vectors have a triple product below this is flat (a tetrahedron gives about 0.77).
const FLAT_CENTRE: f64 = 0.1;
/// A double bond whose substituents are more than 25 degrees from cis or trans is twisted: cos(25 degrees).
const TWIST_COS: f64 = 0.906_307_787;

/// Valences of the neutral element (bond order sum, hydrogens explicit).
fn valences(z: u8) -> &'static [i32] {
    match z {
        1 | 9 | 17 | 35 | 53 => &[1],
        6 | 14 => &[4],
        7 => &[3],
        8 => &[2],
        15 => &[3, 5],
        16 => &[2, 4, 6],
        _ => &[],
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = dot(v, v).sqrt().max(1e-12);
    [v[0] / n, v[1] / n, v[2] / n]
}

/// `Ok` when the molecule is a neutral closed-shell form of supported chemistry with stereo fixed by the coordinates.
pub(super) fn check(mol: &Mol, xyz: &[[f64; 3]]) -> Result<(), Error> {
    let nb = valences_ok(mol)?;
    for site in mol.stereo_sites() {
        match site {
            Site::Tetra(c) => {
                let c = c as usize;
                if nb[c].len() < 3 {
                    continue;
                }
                let v: Vec<[f64; 3]> = nb[c][..3]
                    .iter()
                    .map(|&j| unit(sub(xyz[j], xyz[c])))
                    .collect();
                if dot(v[0], cross(v[1], v[2])).abs() < FLAT_CENTRE {
                    return Err(Error::StereoAmbiguous(c as u32 + 1));
                }
            }
            Site::Db(a, b) => {
                let (a, b) = (a as usize, b as usize);
                let (Some(&p), Some(&q)) = (
                    nb[a].iter().find(|&&j| j != b),
                    nb[b].iter().find(|&&j| j != a),
                ) else {
                    continue;
                };
                let axis = unit(sub(xyz[b], xyz[a]));
                let perp = |from: usize, j: usize| {
                    let d = sub(xyz[j], xyz[from]);
                    let along = dot(d, axis);
                    unit([
                        d[0] - along * axis[0],
                        d[1] - along * axis[1],
                        d[2] - along * axis[2],
                    ])
                };
                let (u, w) = (perp(a, p), perp(b, q));
                // Cis and trans have |cos| near 1; a twist of more than TWIST degrees from either lowers it below the limit.
                if dot(u, w).abs() < TWIST_COS {
                    return Err(Error::StereoAmbiguous(a as u32 + 1));
                }
            }
        }
    }
    Ok(())
}

/// The first half of `check`, also for a flat drawing with implicit hydrogens; returns the neighbours of every atom.
pub(super) fn valences_ok(mol: &Mol) -> Result<Vec<Vec<usize>>, Error> {
    let n = mol.atoms.len();
    let mut nb: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut sum = vec![0_i32; n];
    for b in &mol.bonds {
        let (a, c) = (b.a as usize, b.b as usize);
        nb[a].push(c);
        nb[c].push(a);
        sum[a] += i32::from(b.o);
        sum[c] += i32::from(b.o);
    }
    for (i, a) in mol.atoms.iter().enumerate() {
        let id = i as u32 + 1;
        let z = mzlab_mol::atomic_number(&a.el).unwrap_or(0) as u8;
        if !SUPPORTED.contains(&z) {
            return Err(Error::UnsupportedElement(id));
        }
        let chg = i32::from(a.chg);
        // A charge is only allowed on N, O, P, S next to the opposite charge (nitro, N-oxide): anything else is a zwitterion or a salt form.
        if chg != 0 {
            let paired = nb[i].iter().any(|&j| i32::from(mol.atoms[j].chg) == -chg);
            if !matches!(z, 7 | 8 | 15 | 16) || chg.abs() != 1 || !paired {
                return Err(Error::Protonation(id));
            }
        }
        if !valences(z).contains(&(sum[i] + i32::from(a.h) - chg)) {
            return Err(Error::Protonation(id));
        }
    }
    Ok(nb)
}

#[cfg(test)]
#[path = "fukui_3d_chem_tests.rs"]
mod tests;
