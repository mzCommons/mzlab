//! All Ions runs: the fragmented full scans are MS2 of every ion of the range, as the library of the manufacturer has them. Left at level 1 the fragments
//! would enter the MS1 chromatogram and the feature table. An ion-mobility run marks those frames itself (`ims.rs`). A Q-TOF run calls all its scans
//! level 1: full scans at a collision energy of 0 alternate with full scans at one or more higher energies, and those are found here.

use super::scan::ScanRec;
use super::{AgilentD, SCAN_FULL};
use crate::mzml::Spectrum;
use crate::mzmlwrite::Precursore;

fn energy(r: &ScanRec) -> f64 {
    r.collision_energy.map_or(0.0, f64::abs)
}

impl AgilentD {
    /// Sets level 2 on the fragmented scans when the run has both kinds; a run of one kind keeps the levels of its records.
    pub(super) fn find_all_ions(mut self) -> Self {
        let full = |r: &ScanRec| r.level == 1 && r.scan_type == SCAN_FULL;
        let (mut survey, mut high) = (false, Vec::new());
        let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
        for (k, r) in self.records.iter().enumerate().filter(|(_, r)| full(r)) {
            if energy(r) > 0.0 && !self.energy_varies(r) {
                high.push(k);
            } else {
                survey |= r.collision_energy == Some(0.0);
            }
            // the range of the run, the same for every scan: a record states that of its own points
            for x in ["MinX", "MaxX"].map(|n| self.extra_of_record(r, n).unwrap_or(0.0)) {
                if x.is_finite() && x > 0.0 && r.points > 0 {
                    (lo, hi) = (lo.min(x), hi.max(x));
                }
            }
        }
        if survey && !high.is_empty() && hi > lo {
            high.iter().for_each(|&k| self.records[k].level = 2);
            self.all_ions = Some((lo.floor(), hi.ceil()));
        }
        self
    }

    /// The range of the fragmented ions when the scan is one of an All Ions run.
    pub(super) fn all_ions_of(&self, r: &ScanRec) -> Option<(f64, f64)> {
        self.all_ions.filter(|_| {
            // an ion-mobility run keeps its targeted frames among the others: they name their ion
            let targeted = r.mz_of_interest > 0.0 && self.is_frame(r);
            r.level == 2 && r.scan_type == SCAN_FULL && !targeted
        })
    }

    /// Whether the record is a frame of an ion-mobility run, which states its level itself.
    pub(super) fn is_frame(&self, r: &ScanRec) -> bool {
        self.extra_of_record(r, "FragClass").is_some()
    }

    /// The m/z a fragmentation spectrum names: its precursor, or the centre of the range when no ion was chosen.
    pub(super) fn target_of(&self, r: &ScanRec) -> Option<f64> {
        match self.all_ions_of(r) {
            Some((lo, hi)) => Some((lo + hi) / 2.0),
            None => (r.level >= 2 && r.mz_of_interest > 0.0).then_some(r.mz_of_interest),
        }
    }

    /// The window of an All Ions spectrum: the whole range, no selected ion.
    pub(super) fn all_ions_record(&self, s: &Spectrum, r: &ScanRec) -> Option<Precursore> {
        let (lo, hi) = self.all_ions_of(r)?;
        let half = Some((hi - lo) / 2.0);
        Some(Precursore {
            iso_target: Some((lo + hi) / 2.0),
            iso_lower: half,
            iso_upper: half,
            activation: vec![(
                "MS:1000422".into(),
                "beam-type collision-induced dissociation".into(),
            )],
            energy: self.ce_of(s).map(|ce| ("MS:1000045".into(), ce)),
            ..Precursore::default()
        })
    }
}
