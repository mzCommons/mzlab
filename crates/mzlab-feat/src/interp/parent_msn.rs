//! `parentmsn/1`: the MSn spectra of the parent from its infusion files, one per level and collision energy (the path of the filter string), with the
//! formulas the tree gave to the peaks it kept. Several infusion files make one list: the scans of the same path are one spectrum, an energy of its own
//! is a spectrum of its own. It is shown, never used as a score. Written in the meta of the block `interp` (`parent.msn`).

use mzlab_core::json::{round, Out};
use mzlab_core::msntree_build::{consensus, tree_of, Grouping};

use crate::finder_base::msn::{MsnScan, MsnTree};

/// Peaks under this share of the base peak (percent) are left out of a spectrum.
const MIN_REL: f64 = 0.5;
/// The peaks of a spectrum are the same peak inside this tolerance.
const PPM: f64 = 5.0;

/// One MSn spectrum: the mean of the scans of a path of the filter string.
#[derive(Debug, Clone, PartialEq)]
pub struct MsnSpectrum {
    /// The path as the tree names it (`195@cid30>138@cid35`).
    pub id: String,
    pub level: u8,
    pub activation: String,
    pub energy: f64,
    /// The precursor of the last stage: the calibrated mass of the node when the tree has it, else the nominal one of the path.
    pub precursor_mz: f64,
    /// The formula of the precursor ion, when the tree has one.
    pub formula: Option<String>,
    pub scans: usize,
    pub mz: Vec<f64>,
    /// Percent of the base peak.
    pub rel: Vec<f64>,
    pub formulas: Vec<Option<String>>,
}

/// The spectra of the scans of every infusion file (level 2 and above, in the order of the tree: shorter paths first). `tree` gives the formulas.
pub fn spectra_of(scans: &[MsnScan], tree: Option<&MsnTree>) -> Vec<MsnSpectrum> {
    let a = tree_of(
        scans.iter().map(|s| (s.level, s.path.as_deref())),
        &Grouping::default(),
    );
    a.nodes
        .iter()
        .filter_map(|n| {
            let (nominal, act, ce) = n.key.last()?;
            let spectra: Vec<(Vec<f64>, Vec<f64>)> = n
                .scans
                .iter()
                .map(|&i| (scans[i].mz.clone(), scans[i].it.clone()))
                .collect();
            let (mz, mean, _) = consensus(&spectra, PPM, 0.5, MIN_REL / 100.0);
            let top = mean.iter().copied().fold(0.0, f64::max);
            if mz.is_empty() || top <= 0.0 {
                return None;
            }
            let found = tree.and_then(|t| t.nodes.iter().find(|x| x.id == n.id));
            let formulas = mz
                .iter()
                .map(|m| {
                    found.and_then(|x| {
                        x.peaks
                            .iter()
                            .find(|p| (p.mz_raw - m).abs() <= m * 1e-9)
                            .map(|p| p.formula.clone())
                            .filter(|f| !f.is_empty())
                    })
                })
                .collect();
            Some(MsnSpectrum {
                id: n.id.clone(),
                level: n.level,
                activation: act.clone(),
                energy: *ce,
                precursor_mz: found.and_then(|x| x.prec_mz).unwrap_or(*nominal),
                formula: found.and_then(|x| x.formula.clone()),
                scans: n.scans.len(),
                rel: mean.iter().map(|r| 100.0 * r / top).collect(),
                mz,
                formulas,
            })
        })
        .collect()
}

/// The list as a JSON array (the value of `parent.msn`).
pub fn list_json(o: &mut Out, v: &[MsnSpectrum]) {
    o.raw("[");
    for (i, s) in v.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        o.raw("{\"id\":").str(&s.id);
        o.raw(",\"level\":").int(i64::from(s.level));
        o.raw(",\"activation\":").str(&s.activation);
        o.raw(",\"collision_energy\":").num(s.energy);
        o.raw(",\"precursor_mz\":").num(round(s.precursor_mz, 5));
        o.raw(",\"formula\":").opt_str(s.formula.as_deref());
        o.raw(",\"scans\":").int(s.scans as i64);
        o.raw(",\"peaks\":[");
        for (j, (m, r)) in s.mz.iter().zip(&s.rel).enumerate() {
            o.raw(if j > 0 { "," } else { "" });
            o.raw("[")
                .num(round(*m, 5))
                .raw(",")
                .num(round(*r, 2))
                .raw("]");
        }
        o.raw("],\"formulas\":[");
        for (j, f) in s.formulas.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" });
            o.opt_str(f.as_deref());
        }
        o.raw("]}");
    }
    o.raw("]");
}

#[cfg(test)]
#[path = "parent_msn_tests.rs"]
mod tests;
