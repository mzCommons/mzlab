// Ported from Attributio plugins/metfrag.py (the in-silico fragmentation ranking of MetFrag, without Java or PubChem).
//! In-silico ranking of candidate structures for a feature without a library match. The candidates come from a LOCAL list (PubChemLite-style CSV in the campaign's
//! libraries folder): those whose neutral mass is within `db_ppm` of the precursor are cleaved bond by bond (`review::fragmenter`) and scored like MetFrag's
//! fragmenter score: the weight `mz^0.421 · intensity^0.1307` of the explained peaks over the weight of all the peaks. The bond-energy term of MetFrag and its
//! tolerance `0.005 Da + 10 ppm` are not reproduced (a plain 10 ppm window is used). The result is a hypothesis with its proofs, never an identity.

use crate::attributio::frame::Frame;
use crate::attributio::review::fragmenter::fragment_molecule;
use crate::chem::fragment_tree::{self, FragmentTree, Tolerance};
use crate::chem::graph::Mol;
use crate::sortc::SortC;
use mzlab_core::elements;
use mzlab_core::score_terms::ScoreTerms;

const PROTON: f64 = mzlab_core::elements::PROTON;
const W_MASS: f64 = 0.421;
const W_INT: f64 = 0.1307;

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub smiles: String,
    pub formula: String,
    /// Monoisotopic neutral mass; from the formula or the SMILES when the list gives none.
    pub mass: f64,
    /// PubMed articles and patents that name the compound, as the list counts them: shown beside the score, never part of it (a new transformation product has few).
    pub pubmed: Option<u32>,
    pub patents: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InSilicoOpts {
    pub db_ppm: f64,
    pub frag_ppm: f64,
    pub max_bonds: usize,
    pub top: usize,
    /// Each ranked candidate also carries its score as a weighted sum of named terms (`score_terms`).
    pub terms: bool,
    /// Rounds of cuts of the combinatorial score (`chem::fragment_tree`, 2 is the measured choice); `None` ranks by the single cuts of `fragmenter`.
    pub tree_depth: Option<usize>,
}

impl Default for InSilicoOpts {
    fn default() -> Self {
        InSilicoOpts {
            db_ppm: 5.0,
            frag_ppm: 10.0,
            max_bonds: 200,
            top: 5,
            terms: false,
            tree_depth: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub candidate: Candidate,
    pub score: f64,
    pub explained: Vec<f64>,
    pub mass_ppm: f64,
    pub terms: Option<ScoreTerms>,
}

/// Candidates of a CSV list (`,` or `;`): `Identifier`, `CompoundName`/`Name`, `SMILES`, `MolecularFormula`/`Formula`, `MonoisotopicMass`/`ExactMass`,
/// and the counts `PubMed_Count` and `Patent_Count` when the list has them.
/// Rows without a SMILES are left out.
pub fn read_candidates(text: &str) -> Vec<Candidate> {
    read_candidates_counted(text).0
}

/// `read_candidates` and the number of data rows of the table (the rows left out are the difference).
pub fn read_candidates_counted(text: &str) -> (Vec<Candidate>, usize) {
    let sep = if text.lines().next().is_some_and(|l| l.contains(';')) {
        ';'
    } else {
        ','
    };
    let Ok(f) = Frame::parse(text, sep) else {
        return (Vec::new(), 0);
    };
    let pick = |names: &[&str]| names.iter().find_map(|n| f.col(n));
    let (c_id, c_name, c_smi, c_for, c_mass) = (
        pick(&["Identifier", "id"]),
        pick(&["CompoundName", "Name", "name"]),
        pick(&["SMILES", "smiles"]),
        pick(&["MolecularFormula", "Formula", "formula"]),
        pick(&["MonoisotopicMass", "ExactMass", "mass"]),
    );
    let (c_pub, c_pat) = (pick(&["PubMed_Count"]), pick(&["Patent_Count"]));
    let count = |r: usize, c: Option<usize>| {
        c.and_then(|k| f.num(r, k))
            .filter(|x| *x >= 0.0)
            .map(|x| x as u32)
    };
    let Some(c_smi) = c_smi else {
        return (Vec::new(), f.len());
    };
    let text_of = |r: usize, c: Option<usize>| {
        c.map(|k| f.cell(r, k).trim().to_string())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for r in 0..f.len() {
        let smiles = text_of(r, Some(c_smi));
        if smiles.is_empty() {
            continue;
        }
        let formula = text_of(r, c_for);
        let mass = c_mass
            .and_then(|k| f.num(r, k))
            .or_else(|| {
                elements::parse_formula(&formula)
                    .ok()
                    .map(|x| elements::mass(&x))
            })
            .or_else(|| smiles_mass(&smiles));
        let Some(mass) = mass else { continue };
        out.push(Candidate {
            id: text_of(r, c_id),
            name: text_of(r, c_name),
            smiles,
            formula,
            mass,
            pubmed: count(r, c_pub),
            patents: count(r, c_pat),
        });
    }
    (out, f.len())
}

fn smiles_mass(smiles: &str) -> Option<f64> {
    let m = Mol::parse(smiles.split('.').max_by_key(|p| p.len())?).ok()?;
    Some(elements::mass(&m.formula()))
}

/// MetFrag's fragmenter score of the explained peaks: `Σ w(explained) / Σ w(all)`.
pub fn fragmenter_score(peaks: &[(f64, f64)], explained: &[f64]) -> f64 {
    let w = |mz: f64, it: f64| libm::pow(mz, W_MASS) * libm::pow(it, W_INT);
    let all: f64 = peaks.iter().map(|&(m, i)| w(m, i)).sum();
    let got: f64 = peaks
        .iter()
        .filter(|&&(m, _)| explained.contains(&m))
        .map(|&(m, i)| w(m, i))
        .sum();
    if all > 0.0 {
        got / all
    } else {
        0.0
    }
}

/// The fragmenter score is the sum, over the explained peaks, of the share `w(peak) / Σ w(all)`: `(m/z, share)` of each one.
pub fn fragmenter_contributions(peaks: &[(f64, f64)], explained: &[f64]) -> Vec<(f64, f64)> {
    let w = |mz: f64, it: f64| libm::pow(mz, W_MASS) * libm::pow(it, W_INT);
    let all: f64 = peaks.iter().map(|&(m, i)| w(m, i)).sum();
    if all <= 0.0 {
        return Vec::new();
    }
    peaks
        .iter()
        .filter(|&&(m, _)| explained.contains(&m))
        .map(|&(m, i)| (m, w(m, i) / all))
        .collect()
}

/// Candidates within `db_ppm` of the neutral mass `precursor ∓ proton`, ranked by the fragmenter score (best first, ties by the candidate id); `peaks` are
/// `(m/z, intensity)` of the experimental MS/MS.
pub fn rank(
    precursor_mz: f64,
    pol: &str,
    peaks: &[(f64, f64)],
    cands: &[Candidate],
    o: &InSilicoOpts,
) -> Vec<Ranked> {
    rank_ion(precursor_mz, pol, None, peaks, cands, o)
}

/// `rank` for a precursor whose ion is not the protonated or deprotonated one: `shift` is the mass the ion adds to the neutral molecule (`[M+Na]+`:
/// 22.9892), `None` the proton of the polarity. The fragments are still matched as `[M+H]+` / `[M-H]-` pieces.
pub fn rank_ion(
    precursor_mz: f64,
    pol: &str,
    shift: Option<f64>,
    peaks: &[(f64, f64)],
    cands: &[Candidate],
    o: &InSilicoOpts,
) -> Vec<Ranked> {
    let neutral = match shift {
        Some(s) => precursor_mz - s,
        None if pol == "POS" => precursor_mz - PROTON,
        None => precursor_mz + PROTON,
    };
    let mz: Vec<f64> = peaks.iter().map(|p| p.0).collect();
    let tol = Tolerance {
        da: 0.0,
        ppm: o.frag_ppm,
    };
    let mut out: Vec<Ranked> = Vec::new();
    for c in cands {
        // observed - theoretical, as everywhere (study item A3); the candidate mass is the theoretical one
        let ppm = (neutral - c.mass) / c.mass * 1e6;
        if ppm.abs() > o.db_ppm {
            continue;
        }
        if let Some(depth) = o.tree_depth {
            // a structure that cannot be held (too large) stays in the list, unexplained
            let quality = FragmentTree::new(&c.smiles)
                .map(|t| t.explain(depth, pol, &mz, tol))
                .unwrap_or_else(|| vec![0.0; mz.len()]);
            let score = fragment_tree::weigh(peaks, &quality);
            out.push(Ranked {
                candidate: c.clone(),
                score,
                explained: mz
                    .iter()
                    .zip(&quality)
                    .filter(|x| *x.1 > 0.0)
                    .map(|x| *x.0)
                    .collect(),
                mass_ppm: ppm,
                terms: o.terms.then(|| {
                    ScoreTerms::over_pairs(
                        "fragment_tree_score",
                        score,
                        fragment_tree::contributions(peaks, &quality),
                        6,
                        "score/fragment_tree",
                    )
                }),
            });
            continue;
        }
        let Ok(fr) = fragment_molecule(&c.smiles, pol, &mz, o.frag_ppm, o.max_bonds) else {
            continue;
        };
        let explained: Vec<f64> = fr.explained.iter().map(|e| e.peak).collect();
        out.push(Ranked {
            candidate: c.clone(),
            score: fragmenter_score(peaks, &explained),
            terms: o.terms.then(|| {
                let c = fragmenter_contributions(peaks, &explained);
                ScoreTerms::over_pairs(
                    "fragmenter_score",
                    fragmenter_score(peaks, &explained),
                    c,
                    6,
                    "score/fragmenter",
                )
            }),
            explained,
            mass_ppm: ppm,
        });
    }
    out.sortc_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.candidate.id.cmp(&b.candidate.id))
    });
    out.truncate(o.top.max(1));
    out
}
