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
mod tests {
    use super::*;

    fn scan(level: u8, path: &[(f64, &str, f64)], peaks: &[(f64, f64)]) -> MsnScan {
        MsnScan {
            level,
            path: Some(
                path.iter()
                    .map(|(m, a, e)| (*m, a.to_string(), *e))
                    .collect(),
            ),
            mz: peaks.iter().map(|p| p.0).collect(),
            it: peaks.iter().map(|p| p.1).collect(),
        }
    }

    /// Two infusion files read one after the other: the scans of the same path are one spectrum, the other energy is another.
    #[test]
    fn two_energies_are_two_spectra_and_the_scans_of_a_path_are_one() {
        let p30 = [(305.0, "cid", 30.0)];
        let p45 = [(305.0, "cid", 45.0)];
        let scans = vec![
            scan(1, &[], &[(305.1, 1e6)]),
            scan(2, &p30, &[(261.08, 1000.0), (244.06, 500.0), (200.0, 2.0)]),
            scan(2, &p30, &[(261.08, 2000.0), (244.06, 900.0), (200.0, 4.0)]),
            scan(2, &p45, &[(217.12, 800.0), (261.08, 100.0)]),
        ];
        let got = spectra_of(&scans, None);
        assert_eq!(got.len(), 2);
        let (a, b) = (&got[0], &got[1]);
        assert_eq!((a.level, a.energy, a.scans), (2, 30.0, 2));
        assert_eq!((b.level, b.energy, b.scans), (2, 45.0, 1));
        assert_eq!(a.activation, "cid");
        assert_eq!(a.precursor_mz, 305.0);
        // percent of the base peak, the peak under 0.5 % (200.0: 0.2 %) left out
        assert_eq!(a.mz.len(), 2);
        // the peaks run from low to high m/z: 244.06 at 47.5 %, 261.08 the base peak
        assert!((a.rel[1] - 100.0).abs() < 1e-9);
        assert!((a.rel[0] - 47.5).abs() < 1e-9);
        assert!(a.formulas.iter().all(Option::is_none));
        assert_eq!(b.mz.len(), 2);
        let mut o = Out::default();
        list_json(&mut o, &got);
        assert!(o.0.starts_with(
            "[{\"id\":\"305@cid30\",\"level\":2,\"activation\":\"cid\",\"collision_energy\":30"
        ));
    }

    #[test]
    fn no_msn_scan_gives_no_spectrum() {
        assert!(spectra_of(&[scan(1, &[], &[(305.1, 1e6)])], None).is_empty());
        assert!(spectra_of(&[], None).is_empty());
    }
}
