//! Combinatorial fragmentation of a structure: up to `depth` rounds of cuts, rings included (two bonds of a ring open it into two pieces), each piece kept
//! once with the lowest energy of the bonds that were cut to reach it. `explain` and `weigh` reward the peaks that a piece explains, less so the more energy it takes, for an ion
//! with an odd number of electrons and for each hydrogen moved. The idea is the one of MetFrag (Ruttkies et al. 2016, 10.1186/s13321-016-0115-9); no code
//! of it is used, the bond energies are rounded textbook averages and the weights were fitted on public MassBank spectra of other compounds than the test ones.
//! `fragmenter` stays the one that names and draws the fragments of a single cut.

use super::graph::Mol;
use crate::sortc::SortC;
use mzlab_core::elements::{self, Formula};
use std::collections::BTreeMap;

/// Heavy atoms a structure can have: a piece is a set of bits.
pub const MAX_ATOMS: usize = 128;
const W_MASS: f64 = 0.5;
const W_INT: f64 = 0.45;
/// Energy (kJ/mol) that halves the weight of a peak.
const HALF_ENERGY: f64 = 150.0;
const ODD_ELECTRON: f64 = 0.4;
const PER_HYDROGEN: f64 = 0.9;
const MAX_SHIFT: i32 = 3;

/// How far a peak may lie from a fragment: `da + ppm`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub da: f64,
    pub ppm: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Tolerance {
            da: 0.001,
            ppm: 5.0,
        }
    }
}

/// Bonds one piece can remember: two rounds of cuts, two bonds each.
const TRAIL: usize = 4;

/// A piece: the bonds cut to reach it, by total energy and number, and the first `TRAIL` of them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cost {
    energy: f64,
    cuts: i32,
    trail: [u16; TRAIL],
    /// Rounds that opened a ring.
    rings: u8,
}

impl Cost {
    fn plus(self, energy: f64, bonds: &[usize]) -> Cost {
        let mut trail = self.trail;
        for (slot, b) in trail.iter_mut().skip(self.cuts as usize).zip(bonds) {
            *slot = *b as u16;
        }
        Cost {
            energy: self.energy + energy,
            cuts: self.cuts + bonds.len() as i32,
            trail,
            rings: self.rings + u8::from(bonds.len() == 2),
        }
    }

    fn cheaper(&self, o: &Cost) -> bool {
        self.energy
            .total_cmp(&o.energy)
            .then(self.cuts.cmp(&o.cuts))
            .is_lt()
    }
}

/// A piece as `each_piece` shows it.
pub(super) struct Piece<'a> {
    pub atoms: u128,
    pub mass: f64,
    /// An odd number of electrons.
    pub odd: bool,
    /// The bonds cut to reach it, and how many rounds opened a ring.
    pub cut: &'a [u16],
    pub rings: u8,
}

/// The piece that explains a peak best, with the hydrogens it took (or lost, below 0) and the m/z of its ion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fragment {
    pub quality: f64,
    pub mz: f64,
    atoms: u128,
    moved: i32,
}

impl Fragment {
    /// The atoms of the piece, as positions in the structure the tree was made from.
    pub fn atoms(&self) -> Vec<usize> {
        (0..128).filter(|i| self.atoms >> i & 1 == 1).collect()
    }
}

struct Bond {
    a: usize,
    b: usize,
    energy: f64,
}

/// The molecule as the cuts need it: per atom its mass with the hydrogens it holds and the parity of its electrons.
pub struct FragmentTree {
    bonds: Vec<Bond>,
    next: Vec<Vec<(usize, usize)>>,
    mass: Vec<f64>,
    odd: Vec<bool>,
    /// Element and hydrogens of each atom.
    atoms: Vec<(String, u32)>,
}

/// Average energy of a bond in kJ/mol; an aromatic one lies halfway between single and double.
fn bond_energy(a: &str, b: &str, order: f32) -> f64 {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let (single, double, triple) = match (a, b) {
        ("C", "C") => (346.0, 602.0, 835.0),
        ("C", "N") => (305.0, 615.0, 887.0),
        ("C", "O") => (358.0, 799.0, 1072.0),
        ("C", "S") => (272.0, 573.0, 573.0),
        ("C", "P") => (264.0, 264.0, 264.0),
        ("C", "F") => (485.0, 485.0, 485.0),
        ("C", "Cl") => (327.0, 327.0, 327.0),
        ("Br", "C") => (285.0, 285.0, 285.0),
        ("C", "I") => (213.0, 213.0, 213.0),
        ("N", "N") => (167.0, 418.0, 942.0),
        ("N", "O") => (201.0, 607.0, 607.0),
        ("O", "P") => (335.0, 544.0, 544.0),
        ("O", "S") => (265.0, 522.0, 522.0),
        ("N", "S") => (200.0, 464.0, 464.0),
        ("N", "P") => (200.0, 300.0, 300.0),
        ("P", "S") => (230.0, 335.0, 335.0),
        ("S", "S") => (226.0, 226.0, 226.0),
        _ => (300.0, 500.0, 700.0),
    };
    if order < 1.25 {
        single
    } else if order < 1.75 {
        (single + double) / 2.0
    } else if order < 2.5 {
        double
    } else {
        triple
    }
}

/// Electrons of the outer shell, for the parity only.
fn outer_electrons(el: &str) -> i32 {
    match el {
        "H" | "Na" | "K" | "Li" => 1,
        "B" => 3,
        "C" | "Si" => 4,
        "N" | "P" | "As" => 5,
        "O" | "S" | "Se" => 6,
        _ => 7,
    }
}

/// The search for the bonds whose cut splits a piece (Tarjan), with the atoms that fall on the far side of each.
struct Bridges<'a> {
    tree: &'a FragmentTree,
    piece: u128,
    /// A bond taken as already cut.
    cut: Option<usize>,
    order: [u16; MAX_ATOMS],
    low: [u16; MAX_ATOMS],
    seen: u16,
    found: Vec<(usize, u128)>,
}

impl Bridges<'_> {
    fn of(tree: &FragmentTree, piece: u128, cut: Option<usize>) -> Vec<(usize, u128)> {
        let mut s = Bridges {
            tree,
            piece,
            cut,
            order: [0; MAX_ATOMS],
            low: [0; MAX_ATOMS],
            seen: 0,
            found: Vec::new(),
        };
        s.visit(piece.trailing_zeros() as usize, None);
        s.found
    }

    fn visit(&mut self, u: usize, from: Option<usize>) -> u128 {
        self.seen += 1;
        self.order[u] = self.seen;
        self.low[u] = self.seen;
        let mut below = 1u128 << u;
        let tree = self.tree;
        for &(v, k) in &tree.next[u] {
            if Some(k) == from || Some(k) == self.cut || (self.piece >> v) & 1 == 0 {
                continue;
            }
            if self.order[v] == 0 {
                let far = self.visit(v, Some(k));
                self.low[u] = self.low[u].min(self.low[v]);
                if self.low[v] > self.order[u] {
                    self.found.push((k, far));
                }
                below |= far;
            } else {
                self.low[u] = self.low[u].min(self.order[v]);
            }
        }
        below
    }
}

impl FragmentTree {
    /// The largest part of `smiles`; `None` when it cannot be read or has more than `MAX_ATOMS` heavy atoms.
    pub fn new(smiles: &str) -> Option<FragmentTree> {
        let m = smiles
            .split('.')
            .filter_map(|p| Mol::parse(p).ok())
            .max_by_key(|m| m.atoms.len())?;
        FragmentTree::of(&m, |k| {
            let b = &m.bonds[k];
            bond_energy(&m.atoms[b.a].el, &m.atoms[b.b].el, b.order)
        })
    }

    /// The tree of a structure already read, with the average bond energies.
    pub fn from_mol(m: &Mol) -> Option<FragmentTree> {
        FragmentTree::of(m, |k| {
            let b = &m.bonds[k];
            bond_energy(&m.atoms[b.a].el, &m.atoms[b.b].el, b.order)
        })
    }

    /// The tree of a structure already read, with the energy the caller gives to each bond.
    pub(super) fn of(m: &Mol, energy: impl Fn(usize) -> f64) -> Option<FragmentTree> {
        if m.atoms.is_empty() || m.atoms.len() > MAX_ATOMS {
            return None;
        }
        let bonds: Vec<Bond> = m
            .bonds
            .iter()
            .enumerate()
            .map(|(k, b)| Bond {
                a: b.a,
                b: b.b,
                energy: energy(k),
            })
            .collect();
        let mut next = vec![Vec::new(); m.atoms.len()];
        for (k, b) in bonds.iter().enumerate() {
            next[b.a].push((b.b, k));
            next[b.b].push((b.a, k));
        }
        let h = elements::mass_of("H")?;
        let atoms: Vec<(String, u32)> = m.atoms.iter().map(|a| (a.el.clone(), a.h)).collect();
        let mass = atoms
            .iter()
            .map(|(el, n)| elements::mass_of(el).map(|x| x + f64::from(*n) * h))
            .collect::<Option<Vec<f64>>>()?;
        let odd = m
            .atoms
            .iter()
            .map(|a| (outer_electrons(&a.el) + a.h as i32 - a.charge).rem_euclid(2) == 1)
            .collect();
        Some(FragmentTree {
            bonds,
            next,
            mass,
            odd,
            atoms,
        })
    }

    /// Every piece within two rounds of cuts.
    pub(super) fn each_piece(&self, mut see: impl FnMut(&Piece)) {
        for (piece, cost) in self.pieces(TRAIL / 2) {
            let (mass, odd) = self.weight(piece);
            see(&Piece {
                atoms: piece,
                mass,
                odd,
                cut: &cost.trail[..cost.cuts as usize],
                rings: cost.rings,
            });
        }
    }

    fn weight(&self, piece: u128) -> (f64, bool) {
        let (mut mass, mut odd) = (0.0, false);
        for i in (0..self.mass.len()).filter(|i| (piece >> i) & 1 == 1) {
            mass += self.mass[i];
            odd ^= self.odd[i];
        }
        (mass, odd)
    }

    fn whole(&self) -> u128 {
        u128::MAX >> (MAX_ATOMS - self.mass.len())
    }

    /// Every way to split a piece in two: one bond outside the rings, or two bonds of a ring.
    fn split(&self, piece: u128, cost: Cost, out: &mut dyn FnMut(u128, Cost)) {
        let single = Bridges::of(self, piece, None);
        let mut in_ring = vec![true; self.bonds.len()];
        for &(k, far) in &single {
            in_ring[k] = false;
            let c = cost.plus(self.bonds[k].energy, &[k]);
            out(far, c);
            out(piece & !far, c);
        }
        for (k, b) in self.bonds.iter().enumerate() {
            if !in_ring[k] || (piece >> b.a) & 1 == 0 || (piece >> b.b) & 1 == 0 {
                continue;
            }
            for (j, far) in Bridges::of(self, piece, Some(k)) {
                // each pair once, and only bonds that a ring held
                if j <= k || !in_ring[j] {
                    continue;
                }
                let c = cost.plus(b.energy + self.bonds[j].energy, &[k, j]);
                out(far, c);
                out(piece & !far, c);
            }
        }
    }

    /// The pieces within `depth` rounds of cuts, the whole molecule included.
    fn pieces(&self, depth: usize) -> BTreeMap<u128, Cost> {
        let none = Cost {
            energy: 0.0,
            cuts: 0,
            trail: [0; TRAIL],
            rings: 0,
        };
        let mut all = BTreeMap::from([(self.whole(), none)]);
        let mut front = all.clone();
        for _ in 0..depth {
            let mut found: BTreeMap<u128, Cost> = BTreeMap::new();
            for (&piece, &cost) in &front {
                self.split(piece, cost, &mut |p, c| {
                    if found.get(&p).is_none_or(|x| c.cheaper(x)) {
                        found.insert(p, c);
                    }
                });
            }
            front.clear();
            for (p, c) in found {
                if all.get(&p).is_none_or(|x| c.cheaper(x)) {
                    all.insert(p, c);
                    front.insert(p, c);
                }
            }
        }
        all
    }

    fn hydrogens(&self, piece: u128) -> i32 {
        let held = |i: &usize| (piece >> i) & 1 == 1;
        let h = |i: usize| self.atoms[i].1 as i32;
        (0..self.atoms.len()).filter(held).map(h).sum()
    }

    /// Formula of the ion of a fragment, its charge left out.
    pub fn ion_formula(&self, f: &Fragment, pol: &str) -> Formula {
        let mut out: Formula = Vec::new();
        let mut add = |el: &str, n: u64| match out.iter_mut().find(|x| x.0 == el) {
            Some(x) => x.1 += n,
            None => out.push((el.into(), n)),
        };
        let held = |i: usize| (f.atoms >> i) & 1 == 1;
        for (_, (el, _)) in self.atoms.iter().enumerate().filter(|x| held(x.0)) {
            add(el, 1);
        }
        let z = if pol == "POS" { 1 } else { -1 };
        add("H", (self.hydrogens(f.atoms) + f.moved + z).max(0) as u64);
        out
    }

    /// How well the pieces explain each peak, 0 (not at all) to 1, in the order of `peaks`.
    pub fn explain(&self, depth: usize, pol: &str, peaks: &[f64], tol: Tolerance) -> Vec<f64> {
        let found = self.fragments(depth, pol, peaks, tol);
        found.iter().map(|f| f.map_or(0.0, |f| f.quality)).collect()
    }

    /// Every piece that explains the ion `mz` within `tol`, best first (a piece once, at its best hydrogen shift): where several explain it, which one the
    /// ion comes from is not told.
    pub fn candidates(&self, depth: usize, pol: &str, mz: f64, tol: Tolerance) -> Vec<Fragment> {
        let z = if pol == "POS" { 1.0 } else { -1.0 };
        let h = elements::mass_of("H").unwrap_or(0.0);
        let mut best: BTreeMap<u128, Fragment> = BTreeMap::new();
        for (piece, cost) in self.pieces(depth) {
            let (mass, odd) = self.weight(piece);
            let ion = mass + z * elements::PROTON;
            let shifts = cost.cuts.min(MAX_SHIFT);
            let most = self.hydrogens(piece) + z as i32;
            for moved in (-shifts).max(-most)..=shifts {
                let at = ion + f64::from(moved) * h;
                if (mz - at).abs() > tol.da + at * tol.ppm * 1e-6 {
                    continue;
                }
                let radical = odd ^ (moved.rem_euclid(2) == 1);
                let quality = HALF_ENERGY / (HALF_ENERGY + cost.energy)
                    * if radical { ODD_ELECTRON } else { 1.0 }
                    * libm::pow(PER_HYDROGEN, f64::from(moved.abs()));
                if best.get(&piece).is_none_or(|b| quality > b.quality) {
                    best.insert(
                        piece,
                        Fragment {
                            quality,
                            mz: at,
                            atoms: piece,
                            moved,
                        },
                    );
                }
            }
        }
        let mut out: Vec<Fragment> = best.into_values().collect();
        out.sortc_by(|a, b| b.quality.total_cmp(&a.quality));
        out
    }

    /// The fragment that explains each peak best, in the order of `peaks`; of two equally good ones the nearer in m/z.
    pub fn fragments(
        &self,
        depth: usize,
        pol: &str,
        peaks: &[f64],
        tol: Tolerance,
    ) -> Vec<Option<Fragment>> {
        let mut sorted: Vec<(f64, usize)> = peaks.iter().copied().zip(0..).collect();
        sorted.sortc_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Vec<Option<Fragment>> = vec![None; peaks.len()];
        let z = if pol == "POS" { 1.0 } else { -1.0 };
        let h = elements::mass_of("H").unwrap_or(0.0);
        for (piece, cost) in self.pieces(depth) {
            let (mass, odd) = self.weight(piece);
            let ion = mass + z * elements::PROTON;
            let shifts = cost.cuts.min(MAX_SHIFT);
            // an ion cannot give away more hydrogens than the piece has
            let most = self.hydrogens(piece) + z as i32;
            for moved in (-shifts).max(-most)..=shifts {
                let mz = ion + f64::from(moved) * h;
                let within = tol.da + mz * tol.ppm * 1e-6;
                let start = sorted.partition_point(|p| p.0 < mz - within);
                // the proton brings no electron, each hydrogen moved brings one
                let radical = odd ^ (moved.rem_euclid(2) == 1);
                let quality = HALF_ENERGY / (HALF_ENERGY + cost.energy)
                    * if radical { ODD_ELECTRON } else { 1.0 }
                    * libm::pow(PER_HYDROGEN, f64::from(moved.abs()));
                for p in sorted[start..].iter().take_while(|p| p.0 <= mz + within) {
                    let better = best[p.1].is_none_or(|b| {
                        let nearer = (p.0 - mz).abs() < (p.0 - b.mz).abs();
                        quality > b.quality || (quality == b.quality && nearer)
                    });
                    if better {
                        best[p.1] = Some(Fragment {
                            quality,
                            mz,
                            atoms: piece,
                            moved,
                        });
                    }
                }
            }
        }
        best
    }
}

/// The score of a structure, 0 to 1: how well each peak is explained (`explain`), averaged with the weight `mz^0.5 · intensity^0.45`.
pub fn weigh(peaks: &[(f64, f64)], quality: &[f64]) -> f64 {
    let (mut got, mut all) = (0.0, 0.0);
    for (q, &(m, i)) in quality.iter().zip(peaks) {
        let w = libm::pow(m.max(0.0), W_MASS) * libm::pow(i.max(0.0), W_INT);
        got += w * q;
        all += w;
    }
    if all > 0.0 {
        got / all
    } else {
        0.0
    }
}

/// The score of `weigh` peak by peak: `(m/z, share)` of each explained one; the shares add up to the score.
pub fn contributions(peaks: &[(f64, f64)], quality: &[f64]) -> Vec<(f64, f64)> {
    let w = |m: f64, i: f64| libm::pow(m.max(0.0), W_MASS) * libm::pow(i.max(0.0), W_INT);
    let all: f64 = peaks.iter().map(|&(m, i)| w(m, i)).sum();
    if all <= 0.0 {
        return Vec::new();
    }
    let pairs = quality.iter().zip(peaks).filter(|(q, _)| **q > 0.0);
    pairs.map(|(q, &(m, i))| (m, w(m, i) * q / all)).collect()
}

#[cfg(test)]
#[path = "fragment_tree_tests.rs"]
mod tests;
