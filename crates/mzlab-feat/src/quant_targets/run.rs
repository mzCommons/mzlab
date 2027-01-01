//! One pass per file: the targets grouped by polarity, one sweep of the index per group (every XIC at once, cut in chunks the memory budget
//! takes), each trace through the `peak auto-lr` engine, then the blank flags once every file is done. Every automatic choice goes to the log.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;
use mzlab_core::quant_ions::FileScale;
use mzlab_core::rawxic::tallest;
use mzlab_core::routes::Routes;

use super::filelog::{notes, FileLog};
use super::ions::{self, RowIons};
use super::offsets::{groups, groups_in, offsets, reference, GroupOffset};
use super::outcome::Outcome;
use super::params::{OffsetMode, Params, RtRef};
use super::polarity::{self, Sides};
use super::precursor::column;
use super::ratio::{self, Pairs};
use super::reach::{longest_run, measured, whole_run};
use super::replicates::{self, Cand, RowRep};
use super::rtref::{hints, measure, rt_choices, rt_reference, RtShift};
use super::targets::{parse, Target};
use super::text;
use super::trace::Trace;
use super::{cut, gates};

/// The most files a caller reads at once: past a few, one disk only seeks between the files, and the memory budget is shared by them.
pub const MAX_WORKERS: usize = 8;

/// The tallest peak of one target in one file (raw trace, rounded like `trace xic`), or why there is none: the type `raw xic` shares.
pub(crate) use mzlab_core::rawxic::Hit;

/// One row of the long table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub file: usize,
    pub target: usize,
    pub hit: Option<Hit>,
    pub flags: Vec<&'static str>,
    pub peaks: usize,
    pub half: usize,
    pub offset: f64,
    /// Minutes the target's window was moved in this file (`rt_ref` on; 0 otherwise).
    pub rt_shift: f64,
    /// The first and the last scan the row could read, in min (`None`: no scan at the level).
    pub span: Option<(f64, f64)>,
    /// The ion scale of the row (`ions` on): the factor of its file and polarity and the peak in ions.
    pub ions: Option<RowIons>,
    /// `replicates` on: the local peaks of the trace until `finish` has judged them, then the peak the rule kept for this file.
    pub cands: Vec<Cand>,
    pub rep: Option<RowRep>,
}

impl Row {
    /// Detected: a peak with S/N and shape over the thresholds and its scans present.
    pub fn detected(&self) -> bool {
        self.hit.is_some()
            && !self
                .flags
                .iter()
                .any(|f| matches!(*f, "no_scans" | "no_peak" | "below_threshold" | "bad_shape"))
    }

    /// The state of the value: `detected`, `forced` (a peak under `min_sn` or the shape minimum, its numbers kept and flagged), `absent` (the file has the window and no peak in it) or `na` (no
    /// scan there: nothing was measured). No value is gap-filled, so there is no `filled` state.
    pub fn state(&self) -> &'static str {
        match (&self.hit, self.detected()) {
            (None, _) if self.flags.contains(&"no_scans") => "na",
            (None, _) => "absent",
            (Some(_), true) => "detected",
            (Some(_), false) => "forced",
        }
    }
}

/// An automatic choice of the run: what, the value taken, why.
#[derive(Clone)]
pub(crate) struct Choice {
    pub key: &'static str,
    pub value: String,
    pub reason: String,
}

/// The tallest peak of a trace between `x0` and `x1` and how many the window holds (`rawxic::tallest`, which `raw xic` calls too): the reference row. The rows of the table ask `Trace::tallest`, the same function on peaks already found.
#[inline(never)]
pub(super) fn peak_in(
    rt: &[f64],
    y: &[f64],
    (a, b): (f64, f64),
    p: &Params,
) -> (Option<Hit>, usize, usize, bool) {
    tallest(rt, y, a, b, p.smooth_half, p.valley_pct)
}

/// The flags of a row from its hit (`in_blank` comes after every file).
fn flags(hit: &Option<Hit>, edge: bool, p: &Params) -> Vec<&'static str> {
    let Some(h) = hit else {
        return vec!["no_peak"];
    };
    let mut f: Vec<&'static str> = Vec::new();
    for c in gates::checks(h, p).iter().filter(|c| !c.pass) {
        let w = gates::flag_of(c.name);
        if !f.contains(&w) {
            f.push(w);
        }
    }
    if edge {
        f.push("edge");
    }
    f
}

/// The rows of one file, the measure of its RT reference (`rt_ref` on) and the ion factor of each polarity group (`ions` on).
type OneFile = (Sides, Option<RtShift>, Vec<(Option<i8>, FileScale)>);

/// The row of target `i` in file `k` from its column of the sweep (`None`: the file has no scans at the level).
#[allow(clippy::too_many_arguments)]
fn row_of(
    k: usize,
    i: usize,
    target: &Target,
    p: &Params,
    (offset, rt_shift): (f64, f64),
    scale: Option<&FileScale>,
    trace: Option<&Trace>,
) -> Row {
    let Some(trace) = trace else {
        return Row {
            file: k,
            target: i,
            hit: None,
            flags: vec!["no_scans"],
            peaks: 0,
            half: 0,
            offset,
            rt_shift,
            span: None,
            ions: scale.map(|s| ions::of_hit(s, None, &[], &[])),
            cands: Vec::new(),
            rep: None,
        };
    };
    let (rt, y) = (&trace.rt[..], &trace.y[..]);
    let window = (target.rt_min + rt_shift, target.rt_max + rt_shift);
    let (hit, peaks, half, edge) = trace.tallest((window.0.max(0.0), window.1));
    let flags = if hit.is_none() && !measured(rt, window) {
        vec!["no_scans"]
    } else {
        let mut f = flags(&hit, edge, p);
        if hit.as_ref().is_some_and(|h| gates::saturated(rt, y, h)) {
            f.push("saturated");
        }
        f
    };
    let ions = scale.map(|s| ions::of_hit(s, hit.as_ref(), rt, y));
    Row {
        file: k,
        target: i,
        hit,
        flags,
        peaks,
        half,
        offset,
        rt_shift,
        span: rt.first().copied().zip(rt.last().copied()),
        ions,
        cands: replicates::cands_of(p, rt, y),
        rep: None,
    }
}

/// The rows of one file, in the order of the targets.
fn one_file<R: ReadAt>(
    idx: Index<R>,
    k: usize,
    targets: &[Target],
    p: &Params,
    offs: &[GroupOffset],
    workers: usize,
    (rt_ref, both): (Option<(usize, f64, bool)>, bool),
) -> Result<OneFile> {
    let mut routes = Routes::new(idx);
    let mut sides = Sides::new(targets, both);
    let rt_log = match rt_ref {
        Some((i, expected, blank)) => {
            Some(measure(&mut routes, &targets[i], expected, offs, p, blank)?)
        }
        None => None,
    };
    let shift = rt_log.as_ref().map_or(0.0, |r| r.shift);
    let mut scales = Vec::new();
    for g in offs {
        routes.pol = g.polarity;
        routes.mz_off = g.offset.da;
        // one factor per file and polarity: the scan type and the ion quantum are those of the scans the group sweeps
        let scale = ions::scale_of(&mut routes, p)?;
        if let Some(s) = &scale {
            scales.push((g.polarity, s.clone()));
        }
        let members: Vec<usize> = (0..targets.len())
            .filter(|&i| targets[i].polarity == g.polarity || both && targets[i].polarity.is_none())
            .collect();
        // product ions are read one by one, from the scans of their precursor
        let (products, members): (Vec<usize>, Vec<usize>) =
            (members.into_iter()).partition(|&i| targets[i].precursor.is_some());
        for i in products {
            let t = &targets[i];
            let found = column(&mut routes, t, p)?;
            let mut last: Option<Trace> = None;
            let trace = found.as_ref().map(|(rt, y)| Trace::of(&mut last, rt, y, p));
            let row = row_of(k, i, t, p, (g.offset.da, shift), None, trace);
            sides.put(i, t.polarity.is_none(), g.polarity, row);
        }
        let n = routes.xic_len(p.ms_level);
        // the columns a sweep may hold within half the budget shared by the files read at once (`sweep_matrix` refuses more than half of
        // it): the chunks change nothing in a column
        let per = (mzlab_core::budget::TARGET_BYTES / 2 / workers.max(1) / (8 * n.max(1))).max(1);
        for chunk in members.chunks(per) {
            let centres: Vec<f64> = chunk.iter().map(|&i| targets[i].mz).collect();
            // the memo of the previous chunk is dropped first, so one matrix at a time is held
            routes.forget_sweep();
            let halves: Vec<f64> = (centres.iter().map(|&mz| p.half(mz, false))).collect();
            let m = routes.sweep_by_type(&centres, &halves, p.ms_level, None)?;
            // in the order of the m/z: the same trace comes in a row
            let mut by_mz: Vec<usize> = (0..chunk.len()).collect();
            crate::sortc::by(&mut by_mz, |&a, &b| {
                centres[a].total_cmp(&centres[b]).then(a.cmp(&b))
            });
            let mut last: Option<Trace> = None;
            for c in by_mz {
                let i = chunk[c];
                let (rt, y) = m.column(c);
                let trace = (!m.is_empty()).then(|| Trace::of(&mut last, &rt, &y, p));
                let row = row_of(
                    k,
                    i,
                    &targets[i],
                    p,
                    (g.offset.da, shift),
                    scale.as_ref(),
                    trace,
                );
                sides.put(i, targets[i].polarity.is_none(), g.polarity, row);
            }
            drop(m);
            routes.forget_sweep();
        }
        cut::mark(&mut routes, &mut sides, targets, p)?;
    }
    Ok((sides, rt_log, scales))
}

/// A run checked and ready: parameters, targets, file names with their blank flag, and the choices and warnings known before any file is read.
/// Each file is then one independent `file` pass (any order, any thread) and `finish` joins them in file order, so the bytes do not depend on
/// how the passes were scheduled.
pub struct Job {
    pub(super) p: Params,
    pub(super) targets: Vec<Target>,
    pub(super) names: Vec<String>,
    pub(super) blank: Vec<bool>,
    choices: Vec<Choice>,
    warnings: Vec<String>,
    workers: usize,
    /// The quantifier of each qualifier of the list and the files that are standards.
    pairs: Pairs,
    standard: Vec<bool>,
    /// The reference row of `rt_ref` and the RT it is expected at (`None`: off, or no reference row).
    rt_ref: Option<(usize, f64)>,
}

/// The rows and the log entry of one file.
pub struct FilePass {
    pub(super) rows: Sides,
    pub(super) log: FileLog,
}

pub(super) fn warn(w: &str, list: &mut Vec<String>) {
    if !list.iter().any(|x| x == w) {
        list.push(w.to_string());
    }
}

/// Parameters and targets checked, the blank files and the run-wide choices made; no data read.
pub fn prepare(names: &[String], targets: &[u8], params: &[(String, Value)]) -> Result<Job> {
    let p = Params::of(params)?;
    let targets = parse(targets)?;
    if names.is_empty() {
        return Err(Error::new("err.quant.targets.noFiles"));
    }
    let mut choices: Vec<Choice> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let blank: Vec<bool> = names.iter().map(|n| p.is_blank(n)).collect();
    if !p.blank_pattern.trim().is_empty() && !blank.contains(&true) {
        warn("warn.quant.targets.noBlank", &mut warnings);
    }
    let pairs = ratio::pairs(&targets)?;
    let standard: Vec<bool> = names.iter().map(|n| p.is_standard(n)).collect();
    if !p.standards.trim().is_empty() && !standard.contains(&true) {
        warn("warn.quant.targets.noStandard", &mut warnings);
    }
    if p.offset == OffsetMode::Auto {
        for pol in groups(&targets) {
            let (value, reason) = match reference(&targets, pol) {
                Some(r) => (
                    r.id.clone(),
                    "first standard/parent row of this polarity".to_string(),
                ),
                None => {
                    warn("warn.quant.targets.noReference", &mut warnings);
                    (
                        "0".to_string(),
                        "no standard/parent row: offset 0".to_string(),
                    )
                }
            };
            choices.push(Choice {
                key: text::pol_key(pol),
                value,
                reason,
            });
        }
    }
    let rt_ref = rt_reference(&targets, &p)?;
    rt_choices(&targets, &p, rt_ref, &mut choices, &mut warnings);
    if p.ions {
        choices.push(Choice {
            key: "ion_scale",
            value: "per file and polarity".into(),
            reason: format!(
                "scan type {}; the time of a point from the method values given, else 1 / the ion quantum of the file; the factor and its evidence are in files[].ion_scale",
                p.scan_type.map_or("read from the scans of each file".to_string(), |k| format!("{} (named)", k.name()))
            ),
        });
    }
    if p.smooth_half == 0 {
        choices.push(Choice {
            key: "smooth_half",
            value: "auto".into(),
            reason: "per trace from the FWHM of its tallest peak (column smooth_half)".into(),
        });
    }
    Ok(Job {
        p,
        targets,
        names: names.to_vec(),
        blank,
        choices,
        warnings,
        workers: 1,
        pairs,
        standard,
        rt_ref,
    })
}

impl Job {
    /// The files the caller reads at once: each pass then takes that share of the memory budget for its sweeps (the bytes do not change).
    pub fn with_workers(mut self, workers: usize) -> Self {
        self.workers = workers.max(1);
        self
    }

    /// The files that are standards, by position, in place of the ones `standards` names.
    pub fn with_standards(mut self, standard: Vec<bool>) -> Self {
        self.standard = standard;
        self
    }

    /// Whether the list says which ions belong to one compound, so the run gives ion ratios.
    pub fn has_ratios(&self) -> bool {
        self.pairs.is_some()
    }

    /// How many files the run has.
    pub fn files(&self) -> usize {
        self.names.len()
    }
    /// Whether `name` matches `blank_pattern` (`Params::is_blank`).
    pub fn is_blank(&self, name: &str) -> bool {
        self.p.is_blank(name)
    }
    /// Whether `name` matches `standards` (`Params::is_standard`).
    pub fn is_standard(&self, name: &str) -> bool {
        self.p.is_standard(name)
    }

    /// The pass over file `k` (its index `idx`): the offset of every polarity group, then one sweep per group.
    pub fn file<R: ReadAt>(&self, k: usize, mut idx: Index<R>) -> Result<FilePass> {
        let both =
            self.targets.iter().any(|t| t.polarity.is_none()) && idx.switches(self.p.ms_level)?;
        let groups = groups_in(&self.targets, both);
        let p = &self.p.for_file(&mut idx)?;
        let offs = offsets(&mut idx, &self.targets, groups, p)?;
        let (rows, rt, scales) = one_file(
            idx,
            k,
            &self.targets,
            p,
            &offs,
            self.workers,
            (self.rt_ref.map(|(i, e)| (i, e, self.blank[k])), both),
        )?;
        let log = FileLog {
            name: self.names[k].clone(),
            blank: self.blank[k],
            offsets: offs,
            detected: 0,
            forced: 0,
            min_sn: None,
            min_half: None,
            rt,
            scales,
            window_ppm: p.widest(&self.targets),
            centroid_da: p.centroid_da(&self.targets),
        };
        Ok(FilePass { rows, log })
    }

    /// The passes of every file, in file order, joined: the blank flags, the table and the log.
    pub fn finish(&self, passes: Vec<FilePass>) -> Outcome {
        let mut warnings = self.warnings.clone();
        let mut rows: Vec<Row> = Vec::new();
        let mut files: Vec<FileLog> = Vec::new();
        let mut windows = vec![None; self.names.len()]; // by place in the run: an unread file has no pass
        let voices = polarity::voices(&self.names, &self.blank, &self.standard);
        let taken = polarity::choose(&self.targets, &voices, passes.iter().map(|f| &f.rows));
        let longest = longest_run(passes.iter().flat_map(|f| f.rows.all()));
        let mut choices: Vec<Choice> = self.choices.clone();
        if let Some(t) = &taken {
            warn("warn.quant.targets.bothPolarities", &mut warnings);
            choices.extend(polarity::choices(&self.targets, t));
        }
        for mut f in passes {
            if let (Some(t), true) = (&taken, f.rows.both()) {
                let read = |g: Option<i8>| {
                    (self.targets.iter().zip(t)).any(|(x, side)| x.polarity.or(Some(*side)) == g)
                };
                f.log.offsets.retain(|g| read(g.polarity));
                f.log.scales.retain(|s| read(s.0));
            }
            let mut own = f.rows.take(taken.as_deref());
            whole_run(&mut own, &self.targets, longest);
            for w in f.log.close(&own, &self.targets) {
                warn(w, &mut warnings);
            }
            let _ = own.first().map(|r| windows[r.file] = f.log.window_ppm);
            rows.append(&mut own);
            files.push(f.log);
        }
        let blank = &self.blank;
        // a target detected in a blank flags it in every other file: one pass over the rows
        let mut in_blank = vec![false; self.targets.len()];
        for r in &rows {
            if blank[r.file] && r.detected() {
                in_blank[r.target] = true;
            }
        }
        notes(&rows, &files, &mut warnings);
        for r in rows.iter_mut() {
            if in_blank[r.target] && !blank[r.file] && r.hit.is_some() {
                r.flags.push("in_blank");
            }
        }
        let reps = replicates::on(self, &mut rows, &mut warnings);
        let ratios = (self.pairs.as_ref()).map(|p| ratio::judge(&rows, p, &self.standard));
        let pairs = self.pairs.clone().unwrap_or_default();
        // pointers to a switch the data suggest: stderr of the CLI, the card of the Flow step on the site; never in the table or the log
        let hints = hints(&self.p, &self.targets, &rows, &self.blank);
        Outcome {
            hints,
            csv: text::table(
                &rows,
                &self.names,
                &self.targets,
                (self.p.rt_ref != RtRef::Off, self.p.ions, self.p.replicates),
                ratios.as_deref().map(|r| (r, &*pairs)),
                &windows,
            ),
            log: text::log(
                &self.p,
                &files,
                (&choices[..], &warnings[..]),
                &rows,
                &self.names,
                &self.targets,
                reps.as_deref(),
            ),
            warnings,
            rows,
            names: self.names.clone(),
            targets: self.targets.clone(),
            rt_on: self.p.rt_ref != RtRef::Off,
            ions_on: self.p.ions,
            pairs,
            ratios,
        }
    }
}

/// Every target over every file `open(k)` serves (`names[k]` its file name), one file after the other: the long table, the log and the warnings.
pub fn run<R: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    names: &[String],
    targets: &[u8],
    params: &[(String, Value)],
) -> Result<Outcome> {
    let job = prepare(names, targets, params)?;
    let mut passes = Vec::with_capacity(job.files());
    for k in 0..job.files() {
        passes.push(job.file(k, open(k)?)?);
    }
    Ok(job.finish(passes))
}

/// What a run would do, reading no data (`--dry-run`): `quant-targets-plan/1`.
pub fn plan(names: &[String], targets: &[u8], params: &[(String, Value)]) -> Result<String> {
    let p = Params::of(params)?;
    let targets = parse(targets)?;
    ratio::pairs(&targets)?;
    if names.is_empty() {
        return Err(Error::new("err.quant.targets.noFiles"));
    }
    Ok(text::plan(&p, names, &targets))
}
