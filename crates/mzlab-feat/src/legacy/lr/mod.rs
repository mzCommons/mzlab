//! The Dig of mzFinder on a low-resolution series (unit resolution, full scan), computed on the pipeline of the crate (profile `lr`: L1-L6 and
//! the hypotheses of L7) instead of the former Python engine, with the JSON of `api.run` and `api.detail` that
//! the former page read. The rows of the table are the peaks: no second peak search. MS2, MRM and the in-source fragments come later.

pub mod balance;
pub mod chance;
pub mod coelute;
pub mod cond;
pub mod detail;
pub mod floorchk;
pub mod groups_out;
pub mod isf;
pub mod kin;
pub mod labels;
pub mod merge;
pub mod mrm;
pub mod ms2;
pub mod ms2assoc;
pub mod ms2frag;
pub mod ms2link;
pub mod ms2rep;
pub mod ms2sim;
pub mod ms2target;
pub mod names;
mod parent;
pub mod peak1d;
pub mod peakchk;
pub mod plan;
pub mod points;
pub mod rows;
pub mod spec;
pub mod summary;
pub mod tree;

use std::collections::BTreeSet;

use mzlab_core::elements::{fmt, parse_formula, Formula};
use mzlab_core::idxread::{Index, ReadAt};

use super::series::FileIn;
use super::Res;
use crate::aligned::Aligned;
use cond::GensBy;
use kin::Decay;
use labels::{status, Cell, Crit, GROWS};
use parent::parent_entry;
use plan::{FileLr, ParentLr, Settings};

/// The calibration offset measured on the parent (observed - calculated m/z of its ion).
#[derive(Debug, Clone)]
pub struct Offset {
    pub calc: f64,
    pub observed: f64,
    pub offset: f64,
    pub sample: String,
    pub applied: bool,
}

/// One row of the Dig: the parent (id 0), a hypothesis (or one of its isomer peaks) or an unexpected ion.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub id: i64,
    pub unexpected: bool,
    pub name: String,
    pub alternatives: Vec<String>,
    pub formula: String,
    pub delta: String,
    /// m/z of the ion: calculated for the parent and the hypotheses, observed minus the offset for an unexpected ion.
    pub mz: f64,
    /// m/z of the extraction (with the offset).
    pub mz_x: f64,
    pub steps: u32,
    pub neutral_mass: Option<f64>,
    pub row: Option<usize>,
    /// m/z of the row in the table (the observed centroid).
    pub observed: Option<f64>,
    pub area: f64,
    pub cells: Vec<Cell>,
    pub ref_rt: Option<f64>,
    pub score: Option<f64>,
    pub label: &'static str,
    pub criteria: Vec<Crit>,
    pub isotope_of: Option<i64>,
    /// The condition whose criteria the row carries (the best one); empty in a series of one condition.
    pub cond: String,
    pub generation: Option<&'static str>,
    /// A row made from an MS2 experiment whose ion the Dig does not list (`ms2target`).
    pub ms2_target: bool,
    /// The hypotheses with as many steps as this one match no more than the decoys do (`chance`): the formula is a coincidence of masses.
    pub by_chance: bool,
    /// Prediction level of the rule that gives the formula (`rows::Hyp::pred`); 0 for the parent and the unexpected ions.
    pub pred: u8,
}

/// The whole Dig, kept by the worker for `detail`.
#[derive(Debug, Clone)]
pub struct LrDig {
    pub files: Vec<FileLr>,
    pub lc: Vec<FileIn>,
    pub parent: ParentLr,
    pub settings: Settings,
    pub offset: Option<Offset>,
    pub decay: Option<Decay>,
    pub entries: Vec<Entry>,
    /// Evidence of in-source fragments, `(entry id, verdict)` (`isf::evaluate`; empty until the page asks for it).
    pub isf: Vec<(i64, crate::legacy::lrisf::IsfVerdict)>,
    /// The MS2 matches (`ms2link::ms2_link`; `None` until computed: the pools are empty).
    pub links: Option<ms2link::Links>,
    /// The aligned table of the columns, for the rows that `ms2target` makes from the MS2 experiments (the cells `peakchk` rejected are `CELL_FILLED`).
    pub table: std::sync::Arc<Aligned>,
    /// Whether the parent is a chromatographic peak that falls over time (`parent_check`): without it no product is proposed.
    pub parent_ok: bool,
    /// Matches of the hypotheses against the decoys, one per number of steps (`chance::estimate`; empty when the parent check failed).
    pub chance: Vec<chance::Chance>,
    /// Unexpected ions the Dig does not list: (over `max_unexpected`, isotope peaks or not growing).
    pub unexpected_left: (usize, usize),
    /// The rows of one ion split by the alignment and merged before the kinetics (`merge::merge_split`), with both rows as they were.
    pub merged: Vec<merge::Merge>,
    /// The peak checks of the cells (`peakchk`): S/N per point and whether it is a detected peak.
    pub checks: std::sync::Arc<peakchk::Checks>,
    /// The `pairing` array the files document carried (`samples::notes_json`: the automatic choices that paired the samples with the files), "" when there is none; copied to the summary.
    pub pairing: String,
}

/// `+X-Y`: atoms gained and lost from the parent (empty without both formulas).
pub fn delta(formula: &str, parent: &str) -> String {
    let (Ok(f), Ok(p)) = (parse_formula(formula), parse_formula(parent)) else {
        return String::new();
    };
    let els: BTreeSet<&str> = f.iter().chain(&p).map(|e| e.0.as_str()).collect();
    let n = |g: &Formula, e: &str| g.iter().find(|x| x.0 == e).map_or(0, |x| x.1 as i64);
    let d: Vec<(&str, i64)> = els
        .into_iter()
        .map(|e| (e, n(&f, e) - n(&p, e)))
        .filter(|x| x.1 != 0)
        .collect();
    let part = |pos: bool| -> String {
        let g: Formula = d
            .iter()
            .filter(|x| (x.1 > 0) == pos)
            .map(|x| (x.0.to_string(), x.1.unsigned_abs()))
            .collect();
        if g.is_empty() {
            String::new()
        } else {
            format!("{}{}", if pos { "+" } else { "-" }, fmt(&g))
        }
    };
    format!("{}{}", part(true), part(false))
}

pub(super) fn evaluate(e: &mut Entry, t: &Aligned, lc: &[FileIn], p: labels::Persist) {
    e.cells = match e.row {
        Some(r) => rows::cells(t, r),
        None => vec![Cell::default(); lc.len()],
    };
    e.ref_rt = e.row.map(|r| mzlab_core::json::round(t.rt[r], 4));
    e.observed = e.row.map(|r| t.mz[r]);
    let (sc, cond) = cond::best(lc, &e.cells, p);
    e.cond = cond;
    (e.score, e.label, e.criteria) = (sc.score, sc.label, sc.criteria);
}

/// `evaluate` plus the criterion of the chromatographic peak (`peakchk`), which enters the score.
fn evaluate_peak(e: &mut Entry, t: &Aligned, lc: &[FileIn], s: &Settings, c: &peakchk::Checks) {
    evaluate(e, t, lc, s.persist());
    let labels: Vec<String> = lc.iter().map(|f| f.label.clone()).collect();
    if let Some(k) = peakchk::criterion(t, c, e.row, s, &labels) {
        let ok = status(&e.criteria, "peak in the treated samples") == "pass";
        let mut cr = std::mem::take(&mut e.criteria);
        cr.insert(1.min(cr.len()), k);
        let sc = labels::finish(cr, ok);
        (e.score, e.label, e.criteria) = (sc.score, sc.label, sc.criteria);
    }
}

/// The criteria a product cannot do without: a chromatographic peak, persistence, and formation (absent at time zero or growing). When one
/// fails the row is `weak` (score at most 40) whatever the share of the others: an ion present at t0 that does not grow, or seen in one
/// sample only, is not evidence of a product.
fn weak_unless_formed(e: &mut Entry) {
    let st = |n: &str| status(&e.criteria, n);
    let formed = !(st("absent at time zero") == "fail" && st(GROWS) == "fail");
    let late = st(labels::LATE) == "fail";
    if st(peakchk::PEAK) == "fail" || st(labels::PERSISTS) == "fail" || !formed || late {
        e.score = e.score.map(|x| x.min(40.0));
        e.label = "weak";
    }
}

/// A candidate reached by two transformations, or of a class of hypotheses that matches no more ions than the decoys (`chance`), is at most
/// `possible` (score at most 74): at unit resolution such a match is no evidence of the transformation, but the ion stays in the table.
fn not_strong_by_chance(e: &mut Entry) {
    if e.label == "strong" && (e.steps > 1 || e.by_chance) {
        e.score = e.score.map(|x| x.min(74.0));
        e.label = "possible";
    }
}

pub const PARENT_OK: &str = "parent of the series";

/// A candidate of a parent that `parent_check` does not confirm: it stays in the table, `weak` (score at most 40), because a match to the
/// transformations of a parent that is not in the files is no evidence of a product.
fn orphan(e: &mut Entry, parent: &ParentLr) {
    e.criteria.push(labels::crit(
        PARENT_OK,
        "fail",
        format!(
            "the parent ion {} at m/z {:.2} is not a chromatographic peak that falls over time in these files (check the adduct of the parent): the match to its transformations is no evidence",
            parent.adduct, parent.mz
        ),
    ));
    e.score = e.score.map(|x| x.min(40.0));
    e.label = "weak";
}

/// Isotope check and kinetic generation of one entry (`snapshot` = the entries the isotope is looked for in).
pub(super) fn finish_one(
    e: &mut Entry,
    snapshot: &[Entry],
    lc: &[FileIn],
    s: &Settings,
    gens: &GensBy,
) {
    let hit = rows::isotope_of(e, snapshot, s.tol_da, s.rt_tol_min);
    rows::isotope_crit(e, hit);
    weak_unless_formed(e);
    if status(&e.criteria, GROWS) == "pass"
        && let Some((v, text)) = gens.generation(lc, &e.cells, &e.cond)
    {
        e.criteria
            .push(labels::crit("kinetic generation", "n/a", text));
        e.generation = Some(v);
    }
}

/// Isotope check and kinetic generation of every entry but the parent.
fn finish(entries: &mut [Entry], lc: &[FileIn], s: &Settings, gens: &GensBy) {
    let snapshot: Vec<Entry> = entries.to_vec();
    for e in entries
        .iter_mut()
        .filter(|e| e.id != 0 && e.score.is_some())
    {
        finish_one(e, &snapshot, lc, s, gens);
    }
}

/// The unexpected ions after the isotope check, at most `max_unexpected`: the ones that pass by score then area, then the ones that are weak only
/// because of the chromatographic peak or persistence (they stay visible as `weak`); isotope peaks and ions that do not grow are dropped.
fn keep_unexpected(entries: Vec<Entry>, max: usize) -> (Vec<Entry>, (usize, usize)) {
    let (known, unexp): (Vec<Entry>, Vec<Entry>) = entries.into_iter().partition(|e| !e.unexpected);
    let good: Vec<&Entry> = unexp
        .iter()
        .filter(|e| {
            (status(&e.criteria, GROWS) != "fail" || status(&e.criteria, labels::LATE) == "fail")
                && status(&e.criteria, rows::ISOTOPE) != "fail"
        })
        .collect();
    let mut ord: Vec<usize> = (0..good.len()).collect();
    let sc = |e: &Entry| e.score.unwrap_or(0.0);
    let weak = |e: &Entry| e.label == "weak";
    mzlab_core::sortc::by(&mut ord, |&a, &b| {
        weak(good[a])
            .cmp(&weak(good[b]))
            .then(sc(good[b]).total_cmp(&sc(good[a])))
            .then(good[b].area.total_cmp(&good[a].area))
    });
    let left = (good.len().saturating_sub(max), unexp.len() - good.len());
    let mut out = known;
    out.extend(ord.into_iter().take(max).map(|i| good[i].clone()));
    (out, left)
}

/// The rows of `t` within `tol` of one of the m/z `m`.
fn near(t: &Aligned, m: &[f64], tol: f64) -> Vec<usize> {
    (0..t.len())
        .filter(|&r| m.iter().any(|x| (t.mz[r] - x).abs() <= tol))
        .collect()
}

/// The candidates of the hypotheses and the unexpected ions, each with its chromatographic peak checked, added to `entries`; returns the
/// classes of hypotheses against the decoys (`chance`) and marks `by_chance` on the candidates.
#[allow(clippy::too_many_arguments)]
fn products<R: ReadAt>(
    t: &mut Aligned,
    chk: &mut peakchk::Checks,
    lc: &[FileIn],
    hyps: &[rows::Hyp],
    parent: &ParentLr,
    s: &Settings,
    off: f64,
    entries: &mut Vec<Entry>,
    open: &mut dyn FnMut(usize) -> Res<Index<R>>,
) -> Res<Vec<chance::Chance>> {
    let known: Vec<f64> = hyps.iter().map(|h| h.mz + off).collect();
    let hrows = near(t, &known, s.tol_da);
    peakchk::gate(t, chk, &hrows, s, open)?;
    let (cands, _) = rows::candidates(t, lc, hyps, parent, off, s.tol_da);
    entries.extend(cands);
    for e in entries.iter_mut().skip(1) {
        evaluate_peak(e, t, lc, s, chk);
    }
    if s.discover {
        // the unexpected ions of the table as the pipeline gave it, then checked: one without a real peak stays, `weak`
        let known: Vec<f64> = entries.iter().map(|e| e.mz_x).collect();
        let mut un = rows::unexpected(t, lc, &known, s, off);
        let urows: Vec<usize> = un.iter().filter_map(|e| e.row).collect();
        peakchk::gate(t, chk, &urows, s, open)?;
        for e in un.iter_mut() {
            evaluate_peak(e, t, lc, s, chk);
            if status(&e.criteria, GROWS) == "fail"
                && let Some(c) = labels::late_step(lc, &e.cells)
            {
                e.criteria.push(c);
            }
        }
        entries.extend(un);
    }
    let ions: Vec<f64> = rows::free_rows(t, lc, &[], s)
        .into_iter()
        .map(|r| t.mz[r])
        .collect();
    let odds = chance::estimate(hyps, &ions, off, s.tol_da, parent.mz);
    for e in entries.iter_mut().filter(|e| !e.unexpected && e.id != 0) {
        e.by_chance = !odds.iter().any(|c| c.steps == e.steps && c.above());
    }
    Ok(odds)
}

/// `api.run` on a low-resolution series after the pipeline: `table` = the `.mzfeat` of the full-scan columns (in the order of `plan::columns`),
/// `registry` = the `hypotheses/3` JSON of the hypotheses of the parent, `open(k)` = the `.mzidx` of column `k` (the XICs of `peakchk`).
pub fn dig<R: ReadAt>(
    files_json: &str,
    parent_json: &str,
    settings_json: &str,
    table: &[u8],
    registry: &str,
    open: &mut dyn FnMut(usize) -> Res<Index<R>>,
) -> Res<LrDig> {
    let files = plan::files(files_json)?;
    let pairing = plan::pairing(files_json);
    let parent = plan::parent(parent_json)?;
    let s = plan::settings(settings_json);
    if let Err((name, value)) = plan::gates(settings_json) {
        return Err(format!("err.peak.shapeGate name={name} value={value}"));
    }
    let (mut t, _) = crate::store_read::read_table(table).map_err(|e| e.to_string())?;
    let lc = plan::columns_for(&files, t.n_files)?;
    let merged = merge::merge_split(&mut t, s.merge_da, s.merge_rt_min);
    if lc.is_empty() {
        return Err("full-scan (MS1) files of the sample are required: none found".into());
    }
    let hyps = rows::hypotheses(registry, &parent.adduct)?;
    let mut chk = peakchk::Checks::new(&t);
    let around = near(&t, &[parent.mz], rows::OFFSET_MAX);
    peakchk::gate(&mut t, &mut chk, &around, &s, open)?;
    let (prow, offset) = rows::calibrate(&t, &lc, &parent, &s);
    let off = offset
        .as_ref()
        .filter(|o| o.applied)
        .map_or(0.0, |o| o.offset);
    let (p, parent_ok) = parent_entry(&t, &lc, &parent, &hyps, &s, &chk, prow, off);
    let gens = GensBy::new(&lc, Some(&p.cells), s.groups.reference.as_deref());
    let dec = gens.decay;
    let mut entries = vec![p];
    let odds = products(
        &mut t,
        &mut chk,
        &lc,
        &hyps,
        &parent,
        &s,
        off,
        &mut entries,
        open,
    )?;
    finish(&mut entries, &lc, &s, &gens);
    for e in entries.iter_mut().filter(|e| !e.unexpected && e.id != 0) {
        not_strong_by_chance(e);
    }
    if !parent_ok {
        for e in entries
            .iter_mut()
            .filter(|e| !e.unexpected && e.id != 0 && e.score.is_some())
        {
            orphan(e, &parent);
        }
    }
    let (entries, unexpected_left) = keep_unexpected(entries, s.max_unexpected);
    let shown: Vec<usize> = entries.iter().filter_map(|e| e.row).collect();
    peakchk::forced_snr(&t, &mut chk, &shown, &s, open)?;
    Ok(LrDig {
        files,
        lc,
        parent,
        settings: s,
        offset,
        decay: dec,
        entries,
        isf: Vec::new(),
        links: None,
        table: std::sync::Arc::new(t),
        parent_ok,
        chance: odds,
        unexpected_left,
        merged,
        checks: std::sync::Arc::new(chk),
        pairing,
    })
}
