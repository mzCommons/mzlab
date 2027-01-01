//! The log entry of one file of `quant.targets`: its offsets, RT reference and ion factors, and the counts of its rows.

use mzlab_core::quant_ions::FileScale;

use super::gates;
use super::offsets::GroupOffset;
use super::reach::NO_SCANS;
use super::rtref::RtShift;
use super::run::{warn, Row};
use super::targets::Target;

pub(crate) struct FileLog {
    pub name: String,
    pub blank: bool,
    pub offsets: Vec<GroupOffset>,
    pub detected: usize,
    /// Rows with a peak that missed a check (state `forced`): their evidence is in the log `decisions`.
    pub forced: usize,
    /// The weakest detected rows of the file (target id and value): how close the accepted peaks are to the thresholds.
    pub min_sn: Option<(String, f64)>,
    pub min_half: Option<(String, usize)>,
    pub rt: Option<RtShift>,
    /// The ion-scale factor of each polarity group of the file with the log of its choice (`ions` on; empty otherwise).
    pub scales: Vec<(Option<i8>, FileScale)>,
    /// The ppm window the file was read with (high resolution, no `da`).
    pub window_ppm: Option<f64>,
    /// High-resolution centroid scans read with the default `da`.
    pub centroid_da: bool,
}

impl FileLog {
    /// The counts of a file from its rows and the keys of what it has to say.
    pub fn close(&mut self, rows: &[Row], targets: &[Target]) -> Vec<&'static str> {
        self.detected = rows.iter().filter(|x| x.detected()).count();
        self.forced = rows.iter().filter(|x| x.state() == "forced").count();
        self.min_sn = gates::weakest(rows, targets, |h| h.sn);
        self.min_half =
            gates::weakest(rows, targets, |h| h.half_pts as f64).map(|(id, v)| (id, v as usize));
        let mut out: Vec<&'static str> =
            (self.offsets.iter().filter_map(|g| g.offset.warning())).collect();
        match self.rt.as_ref().map(|r| r.status) {
            Some("weak" | "not_found") => out.push("warn.quant.targets.rtRefNotFound"),
            Some("edge") => out.push("warn.quant.targets.rtRefEdge"),
            Some("ambiguous") => out.push("warn.quant.targets.rtRefAmbiguous"),
            _ => {}
        }
        if rows.iter().any(|x| x.flags.contains(&"no_scans")) {
            out.push(NO_SCANS);
        }
        if self.scales.iter().any(|(_, s)| s.factor.is_none()) {
            out.push("warn.quant.targets.noIonScale");
        }
        out
    }
}

/// The warnings the rows and the files of a run give by themselves.
pub(super) fn notes(rows: &[Row], files: &[FileLog], warnings: &mut Vec<String>) {
    if files.iter().any(|f| f.window_ppm.is_some()) {
        warn("warn.quant.targets.hrWindow", warnings);
    }
    if files.iter().any(|f| f.centroid_da) {
        warn("warn.quant.targets.centroidDa", warnings);
    }
    if rows.iter().any(|r| r.state() == "forced") {
        warn("warn.quant.targets.forced", warnings);
    }
    if rows.iter().any(|r| r.flags.contains(&"saturated")) {
        warn("warn.quant.targets.saturated", warnings);
    }
    if rows.iter().any(|r| r.flags.contains(&super::cut::FLAG)) {
        warn("warn.quant.targets.windowCut", warnings);
    }
}
