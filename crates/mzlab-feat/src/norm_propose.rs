//! A read-only proposal of internal standards for `Method::IstdNearest`: every row ranked by how many of the files that decide the scale have its peak
//! (detection rate), then by its CV over the QC files. Nothing is applied: the user picks the rows, and the thresholds are the user's.

use crate::sortc::SortC;
use mzlab_core::json::Out;

use crate::aligned::{Aligned, CELL_DETECTED};
use crate::filters_blank::covers;
use crate::norm::{decides, measured};
use crate::samples::Sample;

/// The default least detection rate and most candidates listed.
pub const MIN_RATE: f64 = 0.9;
pub const LIMIT: usize = 20;

/// One candidate: its row, detection rate over the deciding files and CV over the QC files (`None` with fewer than two QC peaks).
pub struct Candidate {
    pub row: usize,
    pub rate: f64,
    pub qc_cv: Option<f64>,
}

/// The detection rate counts the peaks the detection found (a gap-filled cell is not one) over the files that measured the row (a run that ended before it is left out).
/// The rows with a detection rate of at least `min_rate`, best first (rate down, CV up, row up), at most `limit`.
pub fn propose(t: &Aligned, samples: &[Sample], min_rate: f64, limit: usize) -> Vec<Candidate> {
    let files: Vec<usize> = (0..t.n_files).filter(|&k| decides(&samples[k])).collect();
    let qc: Vec<usize> = (0..t.n_files)
        .filter(|&k| samples[k].kind == "qc")
        .collect();
    let mut out: Vec<Candidate> = (0..t.len())
        .filter_map(|row| {
            let hit = files
                .iter()
                .filter(|&&k| t.state[t.cell(row, k)] == CELL_DETECTED)
                .count();
            let covering = files.iter().filter(|&&k| covers(t, row, k)).count();
            let rate = hit as f64 / covering.max(1) as f64;
            if rate < min_rate || hit == 0 {
                return None;
            }
            let v: Vec<f64> = qc.iter().filter_map(|&k| measured(t, row, k)).collect();
            let qc_cv = (v.len() >= 2).then(|| {
                let m = v.iter().sum::<f64>() / v.len() as f64;
                (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt() / m
            });
            Some(Candidate { row, rate, qc_cv })
        })
        .collect();
    out.sortc_by(|a, b| {
        b.rate
            .total_cmp(&a.rate)
            .then(
                a.qc_cv
                    .unwrap_or(f64::INFINITY)
                    .total_cmp(&b.qc_cv.unwrap_or(f64::INFINITY)),
            )
            .then(a.row.cmp(&b.row))
    });
    out.truncate(limit);
    out
}

/// The `istd` object of the counts under `istd_propose`: the parameters used and the candidates with id, m/z, RT, detection rate and QC CV.
pub fn to_json(t: &Aligned, samples: &[Sample], min_rate: f64, limit: usize) -> String {
    let c = propose(t, samples, min_rate, limit);
    let mut j = Out::default();
    j.raw("{\"proposal\":true,\"min_rate\":")
        .num(min_rate)
        .raw(",\"limit\":")
        .int(limit as i64)
        .raw(",\"candidates\":[");
    for (i, x) in c.iter().enumerate() {
        j.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(i64::from(t.id(x.row)));
        j.raw(",\"mz\":")
            .num(t.mz[x.row])
            .raw(",\"rt\":")
            .num(t.rt[x.row])
            .raw(",\"rate\":")
            .num(x.rate)
            .raw(",\"qc_cv\":")
            .opt(x.qc_cv)
            .raw("}");
    }
    j.raw("]}");
    j.0
}
