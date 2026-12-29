//! Quality control of an aligned table, numbers only: what each file contributes, how well the replicates agree and how stable the standard is. It
//! judges nothing; the thresholds, if any, are the user's. Cells that count are those of `norm::measured`.

use mzlab_core::json::{round, Out};

use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_TARGETED};
use crate::norm::{measured, Method};
use crate::samples::Sample;
use crate::view::View;

/// Counts of the cells of one file.
#[derive(Debug, Clone, PartialEq)]
pub struct FileQc {
    pub detected: usize,
    pub targeted: usize,
    pub filled: usize,
    pub absent: usize,
    /// Sum of the areas that count.
    pub total: f64,
}

/// Agreement of the replicates of one condition (same type, time, concentration with its unit, and group): the median over the rows with a peak in every replicate
/// of the coefficient of variation (standard deviation over mean, sample or population: `View::cv_ddof`) of their areas. A row whose mean is not above 0
/// (all taken off by the blank) or that has no factor in a file has no CV and is not counted.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupQc {
    pub kind: String,
    pub group: String,
    pub time_min: Option<f64>,
    pub files: Vec<usize>,
    pub rows: usize,
    pub cv_median: f64,
}

pub fn per_file(t: &Aligned) -> Vec<FileQc> {
    let nf = t.n_files;
    let mut out = vec![
        FileQc {
            detected: 0,
            targeted: 0,
            filled: 0,
            absent: 0,
            total: 0.0,
        };
        nf
    ];
    for r in 0..t.len() {
        let base = r * nf;
        let states = &t.state[base..base + nf];
        for (k, q) in out.iter_mut().enumerate() {
            match states[k] {
                CELL_DETECTED => q.detected += 1,
                CELL_TARGETED => q.targeted += 1,
                CELL_FILLED => q.filled += 1,
                CELL_ABSENT => q.absent += 1,
                _ => {}
            }
            q.total += measured(t, r, k).unwrap_or(0.0);
        }
    }
    out
}

/// CV with the divisor n - `ddof` (1 = sample SD, 0 = population SD).
fn cv(v: &[f64], ddof: usize) -> f64 {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - ddof) as f64).sqrt() / m
}

fn median(mut v: Vec<f64>) -> f64 {
    mzlab_core::signal::median_or_in(&mut v, f64::NAN)
}

/// Conditions with at least two replicates, in the order of their first file. Areas are the ones of the view (normalised) when there is one.
pub fn groups(t: &Aligned, samples: &[Sample], view: Option<&View>) -> Vec<GroupQc> {
    let mut out: Vec<GroupQc> = Vec::new();
    let key = |s: &Sample| (s.kind.clone(), s.group.clone(), s.time_min.map(f64::to_bits), s.conc.map(f64::to_bits), s.unit.clone().filter(|_| s.conc.is_some()));
    let mut seen: Vec<_> = Vec::new();
    for s in samples {
        let id = key(s);
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        let files: Vec<usize> = (0..samples.len()).filter(|&j| key(&samples[j]) == id).collect();
        if files.len() < 2 {
            continue;
        }
        let ddof = view.map_or(1, |v| v.cv_ddof);
        let rows = view.map_or_else(|| (0..t.len() as u32).collect::<Vec<_>>(), |v| v.rows.clone());
        let cvs: Vec<f64> = rows
            .iter()
            .filter_map(|&r| {
                let vals: Option<Vec<f64>> = files
                    .iter()
                    .map(|&j| view.map_or_else(|| measured(t, r as usize, j), |v| v.area_at(t, r as usize, j)))
                    .collect();
                vals.map(|v| cv(&v, ddof)).filter(|x| x.is_finite())
            })
            .collect();
        out.push(GroupQc { kind: s.kind.clone(), group: s.group.clone(), time_min: s.time_min, files, rows: cvs.len(), cv_median: median(cvs) });
    }
    out
}

/// Coefficient of variation of the area of the standard over the files that decide the scale (None without a standard or with fewer than two peaks).
pub fn standard_cv(t: &Aligned, samples: &[Sample], method: &Method, ddof: usize) -> Option<f64> {
    let Method::Istd(r) = method else { return None };
    let row = crate::norm::standard(t, r).ok()?;
    let v: Vec<f64> = (0..t.n_files).filter(|&k| crate::norm::decides(&samples[k])).filter_map(|k| measured(t, row, k)).collect();
    (v.len() >= 2).then(|| cv(&v, ddof))
}

/// Rows that have a peak in at least one blank: (blank files, rows considered, rows with a peak in a blank). The rows are those of the view, or all of the table.
pub fn blank_share(t: &Aligned, samples: &[Sample], view: Option<&View>) -> (usize, usize, usize) {
    let blanks: Vec<usize> = (0..t.n_files).filter(|&k| samples[k].kind == "blank").collect();
    let count = view.map_or(t.len(), |v| v.rows.len());
    let hit = (0..count)
        .filter(|&i| {
            let r = view.map_or(i, |v| v.rows[i] as usize);
            blanks.iter().any(|&k| measured(t, r, k).is_some_and(|a| a > 0.0))
        })
        .count();
    (blanks.len(), count, hit)
}

/// M+1/M of the rows (of the view, or all) that have one: (rows with it, minimum, median, maximum). None when the table has no summaries of the rows.
pub fn isotope_ratio(t: &Aligned, view: Option<&View>) -> Option<(usize, f64, f64, f64)> {
    if t.meta.is_empty() {
        return None;
    }
    let count = view.map_or(t.len(), |v| v.rows.len());
    let v: Vec<f64> = (0..count)
        .map(|i| f64::from(t.meta.iso_m1[view.map_or(i, |w| w.rows[i] as usize)]))
        .filter(|x| x.is_finite())
        .collect();
    if v.is_empty() {
        return None;
    }
    let (lo, hi) = (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    Some((v.len(), lo, median(v), hi))
}

/// Use raw measured QC cells like qc_n. Emit only rows with filled contributors.
fn filled_qc(j: &mut Out, t: &Aligned, samples: &[Sample], view: Option<&View>) {
    let qc = crate::qc_rsd::qc_files(samples);
    if qc.is_empty() {
        return;
    }
    let mut sep = "";
    for i in 0..view.map_or(t.len(), |v| v.rows.len()) {
        let row = view.map_or(i, |v| v.rows[i] as usize);
        let (mut n, mut filled) = (0_i64, 0_i64);
        for &k in &qc {
            if measured(t, row, k).is_some() {
                n += 1;
                if t.state[row * t.n_files + k] == CELL_FILLED {
                    filled += 1;
                }
            }
        }
        if filled > 0 {
            j.raw(sep).raw("{\"id\":").int(i64::from(t.id(row)));
            j.raw(",\"qc_n\":").int(n).raw(",\"filled\":").int(filled).raw("}");
            sep = ",";
        }
    }
}

/// Rows with a measured peak in a blank: the highest one, against the injection before it (the rule of `carryover/1`). Raw areas and columns of the table;
/// the percentage is a measure, not proof that the peak was carried over: a contaminant of the solvent gives one too.
fn blank_peaks(j: &mut Out, t: &Aligned, samples: &[Sample], view: Option<&View>) {
    let mut cols: Vec<usize> = (0..samples.len()).collect();
    crate::sortc::by(&mut cols, |&a, &b| samples[a].order.cmp(&samples[b].order));
    let blank: Vec<bool> = cols.iter().map(|&k| samples[k].kind == "blank").collect();
    let mut pairs = mzlab_core::samples::carryover::pairs(&blank);
    if !crate::samples::in_run_order(samples) {
        // the order of the run is not known: no file is the one before
        pairs.iter_mut().for_each(|p| (p.1, p.2) = (0, None));
    }
    let mut sep = "";
    for i in 0..view.map_or(t.len(), |v| v.rows.len()) {
        let row = view.map_or(i, |v| v.rows[i] as usize);
        let (mut n, mut top) = (0_i64, None);
        for &(b, pos, prev) in &pairs {
            let Some(a) = measured(t, row, cols[b]).filter(|a| *a > 0.0) else { continue };
            n += 1;
            // on equal areas the first injected blank stays
            if top.is_none_or(|(_, _, _, best)| a > best) {
                top = Some((cols[b], pos, prev.map(|p| cols[p]), a));
            }
        }
        let Some((blank, pos, prev, area)) = top else { continue };
        let before = prev.and_then(|p| measured(t, row, p));
        j.raw(sep).raw("{\"id\":").int(i64::from(t.id(row))).raw(",\"blank_n\":").int(n);
        j.raw(",\"column\":").int(blank as i64).raw(",\"position\":").int(i64::from(pos));
        j.raw(",\"previous_column\":").opt(prev.map(|p| p as f64)).raw(",\"area\":").num(area);
        j.raw(",\"filled\":").raw(if t.state[row * t.n_files + blank] == CELL_FILLED { "true" } else { "false" });
        j.raw(",\"previous_area\":").opt(before);
        j.raw(",\"carryover_pct\":").opt(before.filter(|p| *p > 0.0).map(|p| round(area / p * 100.0, 2))).raw("}");
        sep = ",";
    }
}

/// The `qc/2` document: per file the counts and the total, per condition the agreement of the replicates, and the stability of the standard.
pub fn to_json(t: &Aligned, samples: &[Sample], view: Option<&View>) -> String {
    let files = per_file(t);
    to_json_with(t, samples, view, &files)
}

/// `to_json` reusing an already-computed `per_file` slice.
pub fn to_json_with(
    t: &Aligned,
    samples: &[Sample],
    view: Option<&View>,
    files: &[FileQc],
) -> String {
    let mut j = Out::default();
    j.raw("{\"schema\":\"qc/2\",\"file\":[");
    for (k, q) in files.iter().enumerate() {
        j.raw(if k > 0 { ",{\"file\":" } else { "{\"file\":" }).str(&samples[k].file);
        j.raw(",\"kind\":").str(&samples[k].kind).raw(",\"injection_order\":").int(i64::from(samples[k].order));
        j.raw(",\"detected\":").int(q.detected as i64).raw(",\"targeted\":").int(q.targeted as i64);
        j.raw(",\"filled\":").int(q.filled as i64).raw(",\"absent\":").int(q.absent as i64);
        j.raw(",\"total_area\":").num(q.total).raw("}");
    }
    j.raw("],\"groups\":[");
    for (i, g) in groups(t, samples, view).iter().enumerate() {
        j.raw(if i > 0 { ",{\"kind\":" } else { "{\"kind\":" }).str(&g.kind);
        j.raw(",\"group\":").str(&g.group).raw(",\"time_min\":").opt(g.time_min);
        j.raw(",\"file\":").int(g.files.len() as i64).raw(",\"rows\":").int(g.rows as i64);
        j.raw(",\"median_cv\":").opt(Some(g.cv_median).filter(|x| x.is_finite())).raw("}");
    }
    // which divisor the CVs used (1 = n - 1, the default since the sample SD; 0 = n, the earlier population SD)
    j.raw("],\"cv_ddof\":").int(view.map_or(1, |v| v.cv_ddof) as i64).raw(",\"standard_cv\":");
    let method = view.map(|v| v.method.clone());
    j.opt(method.and_then(|m| standard_cv(t, samples, &m, view.map_or(1, |v| v.cv_ddof))));
    let (nb, n, hit) = blank_share(t, samples, view);
    j.raw(",\"blanks\":{\"file\":").int(nb as i64).raw(",\"rows\":").int(n as i64).raw(",\"rows_with_peak\":").int(hit as i64).raw("}");
    j.raw(",\"m1_over_m\":");
    match isotope_ratio(t, view) {
        Some((n, lo, med, hi)) => j.raw("{\"rows\":").int(n as i64).raw(",\"min\":").num(lo).raw(",\"median\":").num(med).raw(",\"max\":").num(hi).raw("}"),
        None => j.raw("null"),
    };
    j.raw(",\"discarded\":[");
    if let Some(v) = view {
        for (i, r) in v.rules.iter().enumerate() {
            let n = v.why.iter().filter(|&&w| w as usize == i + 1).count();
            j.raw(if i > 0 { ",{\"rule\":" } else { "{\"rule\":" }).str(r.name()).raw(",\"rows\":").int(n as i64).raw("}");
        }
    }
    j.raw("],\"filled_qc\":[");
    filled_qc(&mut j, t, samples, view);
    j.raw("],\"blank_peaks\":[");
    blank_peaks(&mut j, t, samples, view);
    j.raw("]}");
    j.0
}
