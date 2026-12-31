//! The replicate rule of `quant.targets` (`replicates` on, #9990): a target counts for a group of treated files only when every file of the
//! group has a peak of its own at the same time, and no blank has one there. The rule is the one written before it was measured: a local maximum
//! over +-2 points, noise = MAD of the points within 1.5 min of the apex (outside 0.25 min of it) and never under the 5th percentile of the
//! non-zero points of the trace; S/N >= 5 and at least 5 consecutive points over 3 x noise; apexes within 0.15 min of each other; a blank
//! peak counts from S/N 3 and 3 points. It reads every peak of the trace, not the tallest one, so a background peak cannot hide the product.

use mzlab_core::json::Out;

use super::params::Params;
use super::run::{warn, Job, Row};
use super::targets::Target;

/// The written thresholds (`validazione/tp/replicati-9990` of the private repository).
const SN_MIN: f64 = 5.0;
const POINTS_MIN: usize = 5;
const SN_BLANK: f64 = 3.0;
const POINTS_BLANK: usize = 3;
const K: f64 = 3.0;
const FLANK: f64 = 1.5;
const EXCL: f64 = 0.25;
/// Largest distance in minutes between the apexes of two files (and between an apex and a blank peak).
const TOL: f64 = 0.15;

/// A local peak of one trace with the numbers that justify it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cand {
    pub apex: f64,
    pub sn: f64,
    pub points: usize,
    pub height: f64,
}

/// What a row says about the accepted peak of its file: the numbers of the peak and how many files of its group hold it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowRep {
    pub group: usize,
    pub apex: f64,
    pub sn: f64,
    pub points: usize,
    pub height: f64,
    pub files: usize,
    pub of: usize,
    pub blanks: usize,
}

/// The files of the rule: the groups of treated files and the blanks, as indexes of the run.
pub(crate) struct Setup {
    pub groups: Vec<Vec<usize>>,
    pub blanks: Vec<usize>,
}

/// One accepted peak of a target in a group, with the peak of every file.
pub(crate) struct Found {
    pub group: usize,
    pub target: usize,
    pub apex: f64,
    pub hits: Vec<(usize, Cand)>,
    pub blanks: usize,
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    crate::sortc::by(&mut v, |a, b| a.total_cmp(b));
    v
}

fn median(v: &[f64]) -> f64 {
    let s = sorted(v.to_vec());
    match s.len() {
        0 => 0.0,
        n if n % 2 == 1 => s[n / 2],
        n => (s[n / 2 - 1] + s[n / 2]) / 2.0,
    }
}

/// The 5th percentile of the non-zero points of the trace (linear between order statistics): the lowest level the trace writes.
fn floor_of(y: &[f64]) -> f64 {
    let s = sorted(y.iter().copied().filter(|v| *v > 0.0).collect());
    if s.is_empty() {
        return 1.0;
    }
    let at = 0.05 * (s.len() - 1) as f64;
    let (lo, f) = (at.floor() as usize, at.fract());
    s[lo] + f * (s[(lo + 1).min(s.len() - 1)] - s[lo])
}

/// Every peak of the trace with S/N >= 3 and 3 points: the strong ones are those of S/N >= 5 and 5 points (`strong`), the rest are what a blank is
/// read with. `rt` is ascending.
pub(crate) fn local_peaks(rt: &[f64], y: &[f64]) -> Vec<Cand> {
    let n = y.len().min(rt.len());
    let mut out = Vec::new();
    if n < 5 {
        return out;
    }
    let floor = floor_of(&y[..n]);
    for i in 2..n - 2 {
        let top = y[i];
        // S/N 3 needs the apex over 3 noises, and the noise is never under the floor
        if top <= 0.0 || top < SN_BLANK * floor || y[i - 2..=i + 2].iter().any(|v| *v > top) {
            continue;
        }
        // the noise is never under the floor, so a run of fewer points over 3 x floor cannot be over 3 x noise: the lone blips go before any sorting
        let (mut l, mut r) = (i, i);
        while l > 0 && y[l - 1] > K * floor {
            l -= 1;
        }
        while r < n - 1 && y[r + 1] > K * floor {
            r += 1;
        }
        if r - l + 1 < POINTS_BLANK {
            continue;
        }
        let lo = rt.partition_point(|t| *t < rt[i] - FLANK);
        let hi = rt.partition_point(|t| *t <= rt[i] + FLANK).min(n);
        let base: Vec<f64> = (lo..hi)
            .filter(|j| (rt[*j] - rt[i]).abs() > EXCL)
            .map(|j| y[j])
            .collect();
        let (med, mad) = if base.is_empty() {
            (0.0, 0.0)
        } else {
            let m = median(&base);
            let dev: Vec<f64> = base.iter().map(|v| (v - m).abs()).collect();
            (m, median(&dev))
        };
        let noise = (1.4826 * mad).max(floor);
        let sn = (top - med) / noise;
        if sn < SN_BLANK {
            continue;
        }
        let (mut a, mut b) = (i, i);
        while a > 0 && y[a - 1] > K * noise {
            a -= 1;
        }
        while b < n - 1 && y[b + 1] > K * noise {
            b += 1;
        }
        if b - a + 1 >= POINTS_BLANK {
            out.push(Cand {
                apex: rt[i],
                sn,
                points: b - a + 1,
                height: top,
            });
        }
    }
    out
}

fn strong(c: &Cand) -> bool {
    c.sn >= SN_MIN && c.points >= POINTS_MIN
}

/// The peaks of `target` in each file of `group` and in each blank, all accepted apexes of the first file of the group that every other file
/// repeats within `TOL` (nearest peak) and that no blank has within `TOL`.
fn one<'a>(
    cands: &dyn Fn(usize) -> &'a [Cand],
    group: &[usize],
    blanks: &[usize],
    window: (f64, f64),
) -> Vec<(f64, Vec<(usize, Cand)>)> {
    let Some((&first, rest)) = group.split_first() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for a in cands(first).iter().filter(|c| strong(c)) {
        if a.apex < window.0 || a.apex > window.1 {
            continue;
        }
        let mut hits = vec![(first, a.clone())];
        for &f in rest {
            let near = (cands(f).iter().filter(|c| strong(c)))
                .min_by(|x, y| (x.apex - a.apex).abs().total_cmp(&(y.apex - a.apex).abs()));
            match near {
                Some(c) if (c.apex - a.apex).abs() <= TOL => hits.push((f, c.clone())),
                _ => break,
            }
        }
        if hits.len() == group.len()
            && !blanks
                .iter()
                .any(|&b| cands(b).iter().any(|c| (c.apex - a.apex).abs() <= TOL))
        {
            out.push((a.apex, hits));
        }
    }
    out
}

/// The rule over a run: every accepted peak per target and group, in group, target and apex order. A group of fewer than two files, or a run with no
/// blank, accepts nothing (the rule needs both).
pub(crate) fn judge(rows: &[Row], targets: &[Target], setup: &Setup) -> Vec<Found> {
    let files = rows.iter().map(|r| r.file + 1).max().unwrap_or(0);
    let mut at = vec![usize::MAX; files * targets.len()];
    for (i, r) in rows.iter().enumerate() {
        at[r.file * targets.len() + r.target] = i;
    }
    let mut found = Vec::new();
    if setup.blanks.is_empty() {
        return found;
    }
    for (g, group) in setup.groups.iter().enumerate().filter(|(_, v)| v.len() > 1) {
        for (t, target) in targets.iter().enumerate() {
            let get = |f: usize| -> &[Cand] {
                match at.get(f * targets.len() + t) {
                    Some(&i) if i != usize::MAX => &rows[i].cands,
                    _ => &[],
                }
            };
            for (apex, hits) in one(&get, group, &setup.blanks, (target.rt_min, target.rt_max)) {
                found.push(Found {
                    group: g,
                    target: t,
                    apex,
                    hits,
                    blanks: setup.blanks.len(),
                });
            }
        }
    }
    found
}

/// Writes the evidence on the rows (the first accepted peak of a target in a group) and drops the peaks they carried.
pub(crate) fn apply(rows: &mut [Row], found: &[Found]) {
    let mut at = std::collections::BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        at.insert((r.file, r.target), i);
    }
    for f in found {
        for (file, c) in &f.hits {
            if let Some(&i) = at.get(&(*file, f.target)) {
                rows[i].rep.get_or_insert(RowRep {
                    group: f.group + 1,
                    apex: c.apex,
                    sn: c.sn,
                    points: c.points,
                    height: c.height,
                    files: f.hits.len(),
                    of: f.hits.len(),
                    blanks: f.blanks,
                });
            }
        }
    }
    for r in rows.iter_mut() {
        r.cands = Vec::new();
    }
}

/// The local peaks of a trace when the rule is on.
pub(crate) fn cands_of(p: &Params, rt: &[f64], y: &[f64]) -> Vec<Cand> {
    if p.replicates {
        local_peaks(rt, y)
    } else {
        Vec::new()
    }
}

/// The rule over the rows of a run (`finish`): the evidence goes on the rows and the document of the log comes back.
pub(crate) fn run(
    rows: &mut [Row],
    (p, names, blank, targets): (&Params, &[String], &[bool], &[Target]),
    warnings: &mut Vec<String>,
) -> String {
    let setup = Setup {
        groups: p.replicate_sets(names, blank),
        blanks: (0..names.len()).filter(|&k| blank[k]).collect(),
    };
    for (bad, key) in [
        (
            setup.blanks.is_empty(),
            "warn.quant.targets.replicatesNoBlank",
        ),
        (
            setup.groups.iter().all(|g| g.len() < 2),
            "warn.quant.targets.replicatesFew",
        ),
    ] {
        if bad {
            warn(key, warnings);
        }
    }
    let found = judge(rows, targets, &setup);
    apply(rows, &found);
    let mut o = Out::default();
    log(&mut o, &found, &setup, names, targets);
    o.0
}

/// `run` when the rule is on (the log document), `None` when it is off.
pub(crate) fn on(job: &Job, rows: &mut [Row], warnings: &mut Vec<String>) -> Option<String> {
    job.p.replicates.then(|| {
        run(
            rows,
            (&job.p, &job.names, &job.blank, &job.targets),
            warnings,
        )
    })
}

/// The columns the table gains with `replicates` on.
pub(crate) const HEADER: &str =
    "rep_group,rep_rt,rep_sn,rep_points,rep_height,rep_files,rep_blanks";

/// The cells of one row (empty when no peak of the rule is in that file).
pub(crate) fn cells(rep: &Option<RowRep>) -> String {
    match rep {
        None => ",,,,,,".to_string(),
        Some(r) => format!(
            "{},{},{},{},{},{}/{},{}",
            r.group, r.apex, r.sn, r.points, r.height, r.files, r.of, r.blanks
        ),
    }
}

/// `"replicates"` of the log: the thresholds and every accepted peak with the numbers of each file.
pub(crate) fn log(
    o: &mut Out,
    found: &[Found],
    setup: &Setup,
    names: &[String],
    targets: &[Target],
) {
    o.raw("{\"rule\":{\"min_sn\":").num(SN_MIN);
    o.raw(",\"min_points\":").int(POINTS_MIN as i64);
    o.raw(",\"blank_min_sn\":").num(SN_BLANK);
    o.raw(",\"blank_min_points\":").int(POINTS_BLANK as i64);
    o.raw(",\"apex_tolerance_min\":").num(TOL);
    o.raw(",\"noise_flank_min\":").num(FLANK);
    o.raw("},\"groups\":[");
    for (g, files) in setup.groups.iter().enumerate() {
        o.raw(if g > 0 { "," } else { "" }).raw("{\"files\":");
        o.strs(&files.iter().map(|f| names[*f].clone()).collect::<Vec<_>>());
        o.raw("}");
    }
    o.raw("],\"blanks\":");
    o.strs(
        &setup
            .blanks
            .iter()
            .map(|f| names[*f].clone())
            .collect::<Vec<_>>(),
    );
    o.raw(",\"found\":[");
    for (i, f) in found.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).raw("{\"target\":");
        o.str(&targets[f.target].id);
        o.raw(",\"group\":").int(f.group as i64 + 1);
        o.raw(",\"apex_rt\":").num(f.apex);
        o.raw(",\"blanks_checked\":").int(f.blanks as i64);
        o.raw(",\"files\":[");
        for (j, (file, c)) in f.hits.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).raw("{\"file\":");
            o.str(&names[*file]);
            o.raw(",\"apex_rt\":").num(c.apex);
            o.raw(",\"sn\":").num(c.sn);
            o.raw(",\"points\":").int(c.points as i64);
            o.raw(",\"height\":").num(c.height);
            o.raw("}");
        }
        o.raw("]}");
    }
    o.raw("]}");
}

#[cfg(test)]
#[path = "replicates_tests.rs"]
mod tests;
