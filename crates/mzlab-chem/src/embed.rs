//! 3D embedding of a `Mol3d`: ETKDG geometry (sci-form, MIT) for several seeds, with a light regularisation of the bond lengths (no force field). The conformers are
//! ranked by the UFF single-point energy of the ETKDG geometry (lowest first). Same seed, same geometry.

use crate::lengths::ideal;
use crate::minimize::lbfgs;
use crate::mol3d::Mol3d;
use mzlab_core::error::{Error, Result};
use mzlab_core::sortc::SortC;
use sci_form_core::graph::{
    Atom, Bond, BondOrder, BondStereo, ChiralType, Hybridization, Molecule,
};
use sci_form_ff::forcefield::DETERMINISTIC_TERM_CHUNK;

/// Conformers computed by default; the number is a parameter of `embed`.
pub const DEFAULT_CONFORMERS: usize = 4;

/// One conformer: coordinates in the atom order of the `Mol3d` and the UFF single-point energy (kcal/mol) used to rank it.
pub struct Conf {
    pub xyz: Vec<[f64; 3]>,
    pub energy: f64,
}

/// Up to `n` conformers (seeds `seed`, `seed+997`, ...), lowest energy first. Fails with `error.chem.embed` when none comes out.
pub fn embed(m: &Mol3d, seed: u64, n: usize) -> Result<Vec<Conf>> {
    embed_stereo(m, &Stereo::default(), seed, n)
}

/// Arrangements that a drawing fixes, as atom indices.
#[derive(Default)]
pub struct Stereo {
    /// Centre, its neighbours (the fourth `None` for a lone pair) and whether the last three run counterclockwise seen from the first.
    pub tetra: Vec<(usize, [usize; 3], Option<usize>, bool)>,
    /// Double bond a-b, a neighbour of a, a neighbour of b and whether the two are cis.
    pub double: Vec<([usize; 4], bool)>,
}

impl Stereo {
    /// Whether a geometry has every arrangement.
    pub fn holds(&self, xyz: &[[f64; 3]]) -> bool {
        let d = |a: usize, b: usize| -> [f64; 3] { std::array::from_fn(|k| xyz[a][k] - xyz[b][k]) };
        self.tetra.iter().all(|&(c, r, _, ccw)| {
            let v = dot(d(r[0], c), cross(d(r[1], c), d(r[2], c)));
            v != 0.0 && (v > 0.0) == ccw
        }) && self.double.iter().all(|&([a, b, p, q], cis)| {
            let axis = d(b, a);
            let v = dot(cross(axis, d(p, a)), cross(axis, d(q, b)));
            v != 0.0 && (v > 0.0) == cis
        })
    }

    /// The tag of a centre for the embedding, which reads it in the order of the bonds of the atom.
    fn tag(&self, m: &Mol3d, i: usize) -> ChiralType {
        let Some((_, r, Some(last), ccw)) = self.tetra.iter().find(|t| t.0 == i) else {
            return ChiralType::Unspecified;
        };
        let want = [r[0], r[1], r[2], *last];
        let order: Vec<usize> = incident(m, i)
            .filter_map(|(nb, _)| want.iter().position(|&w| w == nb))
            .collect();
        let swaps = (0..order.len())
            .map(|k| order[k..].iter().filter(|&&x| x < order[k]).count())
            .sum::<usize>();
        if (swaps % 2 == 0) == *ccw {
            ChiralType::TetrahedralCCW
        } else {
            ChiralType::TetrahedralCW
        }
    }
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

/// `embed` for a drawing with fixed stereo: only conformers that have it. The embedding aims at the centres; double bonds are only checked.
pub fn embed_stereo(m: &Mol3d, stereo: &Stereo, seed: u64, n: usize) -> Result<Vec<Conf>> {
    let mut sf = to_sf(m);
    for (i, a) in sf.graph.node_weights_mut().enumerate() {
        a.chiral_tag = stereo.tag(m, i);
    }
    let mut out = Vec::new();
    let mut last = String::from("no attempt");
    for k in 0..n.max(1) as u64 {
        match sci_form_embed::generate_3d_conformer(&sf, seed.wrapping_add(k * 997)) {
            Ok(c) => {
                let flat: Vec<f64> = (0..m.len())
                    .flat_map(|i| (0..3).map(move |j| (i, j)))
                    .map(|(i, j)| c[(i, j)] as f64)
                    .collect();
                let c = conf(&sf, regularize(m, flat));
                if stereo.holds(&c.xyz) {
                    out.push(c);
                } else {
                    last = "stereo".into();
                }
            }
            Err(e) => last = e,
        }
    }
    if out.is_empty() {
        return Err(Error::new("error.chem.embed").with("reason", &last));
    }
    out.sortc_by(|a, b| a.energy.total_cmp(&b.energy));
    Ok(out)
}

fn conf(sf: &Molecule, flat: Vec<f64>) -> Conf {
    let energy = rank_energy(sf, &flat);
    let xyz = flat.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
    Conf { xyz, energy }
}

/// Light regularisation: every bond is pulled to its ideal length while each atom stays near its ETKDG position (a weak spring).
/// It is not a force field: no angles, torsions or non-bonded terms.
fn regularize(m: &Mol3d, start: Vec<f64>) -> Vec<f64> {
    let ideal_len: Vec<f64> = m.bonds.iter().map(|&(a, b, o)| ideal(m, a, b, o)).collect();
    let mut x = start.clone();
    let mut f = |c: &[f64], g: &mut [f64]| {
        g.iter_mut().for_each(|v| *v = 0.0);
        let mut e = 0.0;
        for (&(a, b, _), &r0) in m.bonds.iter().zip(&ideal_len) {
            let d: [f64; 3] = std::array::from_fn(|k| c[3 * a + k] - c[3 * b + k]);
            let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
            e += BOND_K * (r - r0).powi(2);
            for k in 0..3 {
                let t = 2.0 * BOND_K * (r - r0) * d[k] / r;
                g[3 * a + k] += t;
                g[3 * b + k] -= t;
            }
        }
        for (i, (v, s)) in c.iter().zip(&start).enumerate() {
            e += ANCHOR_K * (v - s).powi(2);
            g[i] += 2.0 * ANCHOR_K * (v - s);
        }
        e
    };
    lbfgs(&mut f, &mut x, 300);
    x
}

/// Spring constants of the regularisation (arbitrary units): the bond term dominates, the anchor keeps the ETKDG shape.
const BOND_K: f64 = 100.0;
const ANCHOR_K: f64 = 1.0;

/// UFF single-point energy of a geometry, used only to rank the conformers (the geometry itself is not refined).
fn rank_energy(sf: &Molecule, flat: &[f64]) -> f64 {
    let ff = sci_form_ff::forcefield::builder::build_uff_force_field(sf);
    let mut grad = vec![0.0; flat.len()];
    // the sums of `compute_system_energy_and_gradients`, chunk by chunk for the same bits, without the thread pool it links (one thread in the .wasm)
    ff.iter_terms
        .chunks(DETERMINISTIC_TERM_CHUNK)
        .map(|chunk| {
            chunk.iter().fold(0.0, |e, t| {
                e + t.evaluate_energy_and_inject_gradient(flat, &mut grad)
            })
        })
        .fold(0.0, |e, chunk| e + chunk)
}

/// The sci-form molecule of the same atoms and bonds (explicit hydrogens as atoms, aromatic bonds as such).
fn to_sf(m: &Mol3d) -> Molecule {
    let mut sf = Molecule::new("mzlab");
    let ids: Vec<_> = (0..m.len())
        .map(|i| {
            let mut a = Atom::new(m.el[i], 0.0, 0.0, 0.0);
            a.formal_charge = m.charge[i];
            a.charge = m.charge[i] as f32;
            a.hybridization = hybridization(m, i);
            sf.add_atom(a)
        })
        .collect();
    for &(a, b, o) in &m.bonds {
        sf.add_bond(
            ids[a],
            ids[b],
            Bond {
                order: order(o),
                stereo: BondStereo::None,
            },
        );
    }
    sf
}

fn order(o: u8) -> BondOrder {
    match o {
        1 => BondOrder::Single,
        2 => BondOrder::Double,
        3 => BondOrder::Triple,
        4 => BondOrder::Aromatic,
        _ => BondOrder::Unknown,
    }
}

/// The hybridization rules of the sci-form SMILES reader: aromatic or one double bond sp2, triple or two doubles sp,
/// an N or O next to a double or aromatic bond sp2, otherwise sp3 (hydrogens stay unset).
fn hybridization(m: &Mol3d, i: usize) -> Hybridization {
    if m.el[i] == 1 {
        return Hybridization::Unknown;
    }
    let mine: Vec<u8> = incident(m, i).map(|(_, o)| o).collect();
    let doubles = mine.iter().filter(|&&o| o == 2).count();
    let conjugated = (m.el[i] == 7 || m.el[i] == 8)
        && incident(m, i).any(|(nb, _)| incident(m, nb).any(|(_, o)| o == 2 || o == 4));
    if mine.contains(&4) {
        Hybridization::SP2
    } else if mine.contains(&3) || doubles > 1 {
        Hybridization::SP
    } else if doubles == 1 || conjugated {
        Hybridization::SP2
    } else {
        Hybridization::SP3
    }
}

/// (neighbour, bond order) of atom `i`.
fn incident(m: &Mol3d, i: usize) -> impl Iterator<Item = (usize, u8)> + '_ {
    m.bonds.iter().filter_map(move |&(a, b, o)| {
        if a == i {
            Some((b, o))
        } else if b == i {
            Some((a, o))
        } else {
            None
        }
    })
}
