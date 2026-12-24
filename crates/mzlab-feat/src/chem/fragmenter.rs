// Ported from Attributio src/attributio/review/fragmenter.py. Lives in `chem` so a module without Attributio can cleave a structure; `attributio::review::fragmenter` re-exports it.
//! In-silico systematic bond cleavage: every acyclic single bond of a candidate structure is cut, each side takes a hydrogen, and the ion forms and neutral-loss
//! variants of both sides are matched against the experimental MS/MS peaks within a ppm tolerance. Built on the molecular graph of mzLab (`chem::graph`), no
//! RDKit; the drawing of a fragment is not made here (the page draws the atoms listed in `atoms`).

use super::graph::Mol;
use crate::sortc::SortC;
use mzlab_core::elements::{self, Formula};

/// Python-like `round(x, nd)`: correctly rounded on the exact binary value, ties to even (the decimal formatting of Rust does the same).
pub fn round_to(x: f64, nd: i32) -> f64 {
    if !x.is_finite() || nd < 0 {
        return x;
    }
    format!("{:.*}", nd as usize, x).parse().unwrap_or(x)
}

const ION_H: f64 = mzlab_core::elements::PROTON;

/// A peak matched by an ion form of a fragment.
#[derive(Clone, Debug, PartialEq)]
pub struct FragMatch {
    pub peak: f64,
    pub mz_th: f64,
    pub ppm: f64,
    pub formula: String,
    pub loss: String,
    pub var: &'static str,
}

/// One side of a cleaved bond.
#[derive(Clone, Debug, PartialEq)]
pub struct FragmentSide {
    pub formula: String,
    pub mass: f64,
    pub mz_pos: f64,
    pub mz_neg: f64,
    /// Heavy atoms of the fragment (indices of the SMILES, 0-based).
    pub atoms: Vec<usize>,
    pub matches: Vec<FragMatch>,
}

/// A cleaved bond with the two sides.
#[derive(Clone, Debug, PartialEq)]
pub struct BondCut {
    pub bond_idx: usize,
    /// The two atoms of the bond (0-based, as the atoms of the SMILES).
    pub atoms: (usize, usize),
    pub label: String,
    pub atom1: String,
    pub atom2: String,
    pub frag1: Option<FragmentSide>,
    pub frag2: Option<FragmentSide>,
}

/// The best fragment for an experimental peak.
#[derive(Clone, Debug, PartialEq)]
pub struct ExplainedPeak {
    pub peak: f64,
    pub formula: String,
    pub mz_th: f64,
    pub ppm: f64,
    pub loss: String,
    pub bond_label: String,
    pub atoms: Vec<usize>,
}

/// All the cleavages of a structure and the peaks they explain (sorted by m/z).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fragmentation {
    pub bonds: Vec<BondCut>,
    pub explained: Vec<ExplainedPeak>,
}

impl Fragmentation {
    pub fn n_explained(&self) -> usize {
        self.explained.len()
    }
}

/// The losses tried on a piece: name, and what it takes away.
const LOSSES: [(&str, &[(&str, u64)]); 5] = [
    ("-H2O", &[("H", 2), ("O", 1)]),
    ("-2H2O", &[("H", 4), ("O", 2)]),
    ("-CO", &[("C", 1), ("O", 1)]),
    ("-CO2", &[("C", 1), ("O", 2)]),
    ("-NH3", &[("N", 1), ("H", 3)]),
];

/// The ion forms of a piece as (form, formula, m/z, loss). `f` is the neutral piece, closed with H where the bond was cut; `cut` is false for the
/// uncut molecule. A loss is tried when the ion holds its atoms. A piece without hydrogens has no deprotonated ion.
fn variants(f: &Formula, pol: &str, cut: bool) -> Vec<(&'static str, String, f64, &'static str)> {
    let (f_str, mass) = (elements::fmt(f), elements::mass(f));
    let z = if pol == "POS" { 1.0 } else { -1.0 };
    let ion = mass + z * ION_H;
    let count = |e: &str| f.iter().find(|x| x.0 == e).map_or(0, |x| x.1);
    let h = count("H");
    // without a hydrogen there is nothing to deprotonate: no such ion and none of its losses
    let has_ion = z > 0.0 || h > 0;
    let mut v = Vec::new();
    if has_ion {
        v.push(("ion", f_str.clone(), ion, ""));
    }
    // one electron less (positive) or more (negative) than the neutral
    let radical = mass - z * elements::ELECTRON;
    v.push(("radical", f_str.clone(), radical, "(radical)"));
    if cut && pol == "POS" && h > 0 {
        // the bond breaks and the piece keeps the charge (R+, a benzyl cation): no hydrogen comes in its place
        let mut r = f.clone();
        for x in r.iter_mut().filter(|x| x.0 == "H") {
            x.1 -= 1;
        }
        r.retain(|x| x.1 > 0);
        let mz = elements::mass(&r) - elements::ELECTRON;
        v.push(("cation", elements::fmt(&r), mz, ""));
    }
    // the hydrogens of the ion: one more or one less than the neutral
    let ion_h = if z > 0.0 { h + 1 } else { h.saturating_sub(1) };
    for (name, parts) in LOSSES.into_iter().filter(|_| has_ion) {
        let holds = |x: &(&str, u64)| x.1 <= if x.0 == "H" { ion_h } else { count(x.0) };
        if parts.iter().all(holds) {
            let lost: f64 = parts
                .iter()
                .map(|(e, n)| elements::mass_of(e).unwrap_or(0.0) * *n as f64)
                .sum();
            v.push((name, format!("{f_str}{name}"), ion - lost, name));
        }
    }
    v
}

/// The side of a cut with the hydrogen that replaces the attachment point.
fn side_formula(m: &Mol, keep: &[bool]) -> Formula {
    let mut f = m.formula_of(keep);
    match f.iter_mut().find(|(e, _)| e == "H") {
        Some(h) => h.1 += 1,
        None => f.push(("H".to_string(), 1)),
    }
    f
}

fn atom_label(m: &Mol, i: usize) -> String {
    format!("{}{}", m.atoms[i].el, i + 1)
}

/// The largest piece (heavy atoms) of a SMILES with salts or mixtures.
fn main_piece(smiles: &str) -> Option<(Mol, String)> {
    smiles
        .split('.')
        .filter_map(|p| Mol::parse(p).ok().map(|m| (m, p.to_string())))
        .max_by_key(|(m, _)| m.atoms.len())
}

struct Ctx<'a> {
    peaks: &'a [f64],
    ppm_tol: f64,
    pol: &'a str,
    /// False for the uncut molecule.
    cut: bool,
}

fn side_of(
    m: &Mol,
    keep: &[bool],
    ctx: &Ctx,
    label: &str,
    best: &mut Vec<ExplainedPeak>,
) -> FragmentSide {
    match_formula(side_formula(m, keep), keep, ctx, label, best)
}

/// The ion forms and losses of the piece `keep` of formula `f` against the peaks of `ctx`.
fn match_formula(
    f: Formula,
    keep: &[bool],
    ctx: &Ctx,
    label: &str,
    best: &mut Vec<ExplainedPeak>,
) -> FragmentSide {
    let f_str = elements::fmt(&f);
    let mass = elements::mass(&f);
    let atoms: Vec<usize> = (0..keep.len()).filter(|&i| keep[i]).collect();
    let mut matches = Vec::new();
    for (var, v_formula, mz_th, loss) in variants(&f, ctx.pol, ctx.cut) {
        for &p in ctx.peaks {
            let ppm = (p - mz_th) / mz_th * 1e6;
            if ppm.abs() > ctx.ppm_tol {
                continue;
            }
            matches.push(FragMatch {
                peak: p,
                mz_th: round_to(mz_th, 5),
                ppm: round_to(ppm, 2),
                formula: v_formula.clone(),
                loss: loss.to_string(),
                var,
            });
            let cand = ExplainedPeak {
                peak: p,
                formula: v_formula.clone(),
                mz_th: round_to(mz_th, 5),
                ppm: round_to(ppm, 2),
                loss: loss.to_string(),
                bond_label: label.to_string(),
                atoms: atoms.clone(),
            };
            match best.iter_mut().find(|e| e.peak == p) {
                Some(e) if ppm.abs() < e.ppm.abs() => *e = cand,
                Some(_) => {}
                None => best.push(cand),
            }
        }
    }
    FragmentSide {
        formula: f_str,
        mass: round_to(mass, 5),
        mz_pos: round_to(mass + ION_H, 5),
        mz_neg: round_to(mass - ION_H, 5),
        atoms,
        matches,
    }
}

/// The uncut molecule against the peaks: its ion and the losses the pieces are given too (no hydrogen is added, since no bond is cut).
pub fn whole_molecule(m: &Mol, pol: &str, exp_peaks: &[f64], ppm_tol: f64) -> FragmentSide {
    let keep = vec![true; m.atoms.len()];
    let ctx = Ctx {
        peaks: exp_peaks,
        ppm_tol,
        pol,
        cut: false,
    };
    match_formula(m.formula_of(&keep), &keep, &ctx, "", &mut Vec::new())
}

/// Cleaves the acyclic single bonds of `smiles` (the first `max_bonds`), computes the fragments and matches them against `exp_peaks` within `ppm_tol`.
pub fn fragment_molecule(
    smiles: &str,
    pol: &str,
    exp_peaks: &[f64],
    ppm_tol: f64,
    max_bonds: usize,
) -> Result<Fragmentation, String> {
    if smiles.trim().is_empty() {
        return Err("No SMILES provided".into());
    }
    // a mixture (salt, co-crystal) gives three pieces at every cut, which the reference tool skips: no cleavage is made
    if smiles.split('.').filter(|p| !p.trim().is_empty()).count() > 1 {
        main_piece(smiles).ok_or("Invalid SMILES")?;
        return Ok(Fragmentation::default());
    }
    let (m, _) = main_piece(smiles).ok_or("Invalid SMILES")?;
    let on_ring = m.ring_bonds();
    // an aromatic-looking bond outside a ring (a biaryl bond) is single, as in the reference tool
    let breakable: Vec<usize> = (0..m.bonds.len())
        .filter(|&k| !on_ring[k] && (m.bonds[k].order == 1.0 || m.bonds[k].order == 1.5))
        .take(max_bonds)
        .collect();
    let peaks: Vec<f64> = exp_peaks.iter().cloned().filter(|p| *p > 0.0).collect();
    let ctx = Ctx {
        peaks: &peaks,
        ppm_tol,
        pol,
        cut: true,
    };
    let mut out = Fragmentation::default();
    for k in breakable {
        let (a, b) = (m.bonds[k].a, m.bonds[k].b);
        let label = format!("{}-{}", atom_label(&m, a), atom_label(&m, b));
        let (sa, sb) = m.sides(k);
        let lowest_first = sa.iter().position(|&x| x) < sb.iter().position(|&x| x);
        let (first, second) = if lowest_first { (&sa, &sb) } else { (&sb, &sa) };
        let f1 = side_of(&m, first, &ctx, &label, &mut out.explained);
        let f2 = side_of(&m, second, &ctx, &label, &mut out.explained);
        out.bonds.push(BondCut {
            bond_idx: k,
            atoms: (a, b),
            label,
            atom1: atom_label(&m, a),
            atom2: atom_label(&m, b),
            frag1: Some(f1),
            frag2: Some(f2),
        });
    }
    out.explained
        .sortc_by(|x, y| x.peak.partial_cmp(&y.peak).unwrap());
    Ok(out)
}

#[cfg(test)]
#[path = "fragmenter_tests.rs"]
mod tests;
