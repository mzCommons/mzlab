//! The pass over the table: reads each file of the series once (the MS2 scans of the candidate rows and of the parent, the purity, the MS1 at the
//! apex), calibrates every file on the parent and its known fragments, then interprets each row. `build` is the entry point.

use mzlab_core::elements::{mass, parse_formula, Formula};
use mzlab_core::idxread::{Index, ReadAt};

use super::apex::apex_ms1_many;
use super::change::{Change, Changes};
use super::comparison::{self, VsParent};
use super::drawing::{self, Drawing};
use super::edit::{self, Candidate, IsoCheck};
use super::filters::{self, FileCal, RowFacts};
use super::ms2link::{self, Isomers, LinkParams, Ms2Scan, Pooled};
use super::parent_msn;
use super::qc_evidence::{self, Apart, QcEvidence};
use super::site::{self, SiteReport};
use super::tree::{self, LibNode, NodeState, TreeCtx};
use crate::chem::positions::{Peak, Pol};
use crate::finder_base::ms2::{Consensus, Ms2Sorted};
use crate::finder_base::series::{Hyp, Parent};
use crate::prof::{report, time};
use crate::table::{no_peak, Aligned};
use crate::tp::{NO_PARENT, ST_PARENT, ST_TP, ST_UNEXPLAINED};

pub type Res<T> = Result<T, String>;

/// What the pass reads.
pub struct Inputs<'a> {
    pub table: &'a Aligned,
    pub parent: &'a Parent,
    /// The registry `hypotheses/3` as a list.
    pub hyps: &'a [Hyp],
    pub polarity: i8,
    /// The thresholds of the link (`LinkParams::default()` is the page's).
    pub link: &'a LinkParams,
}

/// The interpretation of one row.
pub struct RowInterp {
    pub row: usize,
    pub id: u32,
    pub change: Vec<Candidate>,
    /// The ion of the row (m/z, role) the change was read on, when the reference ion of the row fits no hypothesis and another ion of its family does.
    pub on: Option<(f64, u8)>,
    /// The row (id) and the rule the network explains this one with, when no hypothesis fits it.
    pub from: Option<(u32, String)>,
    /// Why a product has no change: `network` (its source has no formula either), `ms2` or `hypothesis` (one with no formula, or outside `match_ppm`).
    pub why: Option<&'static str>,
    pub iso: Option<IsoCheck>,
    /// Observed m/z of the monoisotopic peak at the apex and the file where it was read.
    pub mz_obs: Option<(f64, usize)>,
    pub scans: Vec<Ms2Scan>,
    pub files_with_ms2: usize,
    pub pooled: Pooled,
    pub vs_parent: Option<VsParent>,
    pub tree: Vec<NodeState>,
    /// The position of the change and the form of its drawing (None without a structure of the parent or a known change).
    pub site: Option<SiteReport>,
    pub drawing: Option<Drawing>,
    /// The code of the filter that hid the row after the interpretation (F5).
    pub hidden: Option<&'static str>,
    /// What the `qc` and `pool` files say of the row (None without such a file); never part of the series.
    pub qc: Option<QcEvidence>,
}

pub struct Output {
    pub rows: Vec<RowInterp>,
    pub registry: filters::Registry,
    pub cals: Vec<FileCal>,
    pub nodes: Vec<LibNode>,
    pub entries: Vec<LibNode>,
    pub n_files: usize,
    pub link: LinkParams,
    /// The MS2 of the parent pooled over the files (empty without a DDA scan of it); the meta of the block keeps it for `tp-evidence/1`.
    pub parent_ms2: Consensus,
    /// The MSn spectra of the parent from its infusion files (`parentmsn/1`, one per level and energy); empty without an infusion.
    pub msn: Vec<parent_msn::MsnSpectrum>,
    /// How many infusion files they come from.
    pub infusions: usize,
}

/// A row worth interpreting and where its peak lies in each file.
struct Work {
    row: usize,
    limits: Vec<(f64, f64)>,
    best: usize,
    scans: Vec<Ms2Scan>,
    iso: Option<([f64; 3], f64)>,
}

/// The window of the peak of `row` in file `k`: the edges of the row around the apex of that file; `NaN` where the row has no peak there.
pub(super) fn limits(t: &Aligned, row: usize, k: usize) -> (f64, f64) {
    let cell = row * t.n_files + k;
    if no_peak(t.state[cell]) {
        return (f64::NAN, f64::NAN);
    }
    let apex = if t.apex_rt[cell].is_finite() {
        f64::from(t.apex_rt[cell])
    } else {
        t.rt[row]
    };
    let (lo, hi) = if t.meta.is_empty() {
        (0.05, 0.05)
    } else {
        let q = t.meta.get(row);
        (
            t.rt[row] - f64::from(q.rt_lo),
            f64::from(q.rt_hi) - t.rt[row],
        )
    };
    let ok = |x: f64| if x.is_finite() && x > 0.0 { x } else { 0.05 };
    (apex - ok(lo), apex + ok(hi))
}

fn best_file(t: &Aligned, row: usize, apart: &Apart) -> usize {
    // a peak with no usable area comes after every measured one
    let area = |k: usize| t.measured(row, k).unwrap_or(0.0);
    (0..t.n_files)
        .filter(|&k| !apart.has(k) && !no_peak(t.state[t.cell(row, k)]))
        .max_by(|&a, &b| area(a).total_cmp(&area(b)))
        .unwrap_or(0)
}

fn ppm(obs: f64, theo: f64) -> f64 {
    (obs - theo) / theo * 1e6
}

/// Errors in ppm of the peaks of `scans` that match an entry of the library (at least 5 % of the base peak of the scan).
fn fragment_errors(scans: &[Ms2Scan], entries: &[LibNode]) -> Vec<f64> {
    let mut out = vec![];
    for s in scans {
        let top = s.it.iter().copied().fold(0.0, f64::max);
        for m in
            s.mz.iter()
                .zip(&s.it)
                .filter(|(_, i)| **i >= 0.05 * top)
                .map(|x| x.0)
        {
            if let Some(e) = entries.iter().find(|e| (m - e.mz).abs() <= e.mz * 10e-6) {
                out.push(ppm(*m, e.mz));
            }
        }
    }
    out
}

pub(super) fn delta_mass(
    parent: &Formula,
    cand: Option<&Candidate>,
    mz: f64,
    parent_mz: f64,
) -> f64 {
    match cand.and_then(|c| parse_formula(&c.neutral_formula).ok()) {
        Some(f) => mass(&f) - mass(parent),
        None => mz - parent_mz,
    }
}

/// Reads the file `k`: fills the scans of the work items and the parent, and the MS1 at the apex. Returns the parent scans and the parent error.
fn read_file<R: ReadAt>(
    ix: &mut Index<R>,
    k: usize,
    inp: &Inputs,
    work: &mut [Work],
    parent_row: Option<usize>,
) -> Res<(Vec<Ms2Scan>, Option<f64>)> {
    let t = inp.table;
    let mut all: Vec<(usize, Ms2Scan)> = vec![];
    let m2 = time("ms2 index", || Ms2Sorted::of(ix));
    let rows = work
        .iter()
        .map(|w| w.row)
        .chain(parent_row.map(|_| usize::MAX));
    for (wi, row) in rows.enumerate() {
        let (r, lim) = match (row, parent_row) {
            (usize::MAX, Some(p)) => (p, limits(t, p, k)),
            _ => (row, work[wi].limits[k]),
        };
        if lim.0.is_finite() {
            let picked = time("pick scans", || {
                ms2link::pick_scans_in(ix, &m2, k, t.mz[r], lim, inp.link)
            });
            all.extend(picked.into_iter().map(|s| (wi, s)));
        }
    }
    let mut scans: Vec<Ms2Scan> = all.iter().map(|x| x.1.clone()).collect();
    time("purity", || {
        ms2link::fill_purity_with(ix, inp.polarity, &mut scans, inp.link)
    })
    .map_err(|e| e.to_string())?;
    time("peaks", || ms2link::fill_peaks(ix, &mut scans)).map_err(|e| e.to_string())?;
    let mut parent_scans = vec![];
    for ((wi, _), s) in all.iter().zip(scans) {
        match work.get_mut(*wi) {
            Some(w) => w.scans.push(s),
            None => parent_scans.push(s),
        }
    }
    let apex_of = |row: usize| {
        let a = t.apex_rt[row * t.n_files + k];
        if a.is_finite() {
            f64::from(a)
        } else {
            t.rt[row]
        }
    };
    let own: Vec<usize> = (0..work.len()).filter(|&i| work[i].best == k).collect();
    let mut reqs: Vec<(f64, f64)> = own
        .iter()
        .map(|&i| (t.mz[work[i].row], apex_of(work[i].row)))
        .collect();
    let parent_at = parent_row.filter(|&p| limits(t, p, k).0.is_finite());
    reqs.extend(parent_at.map(|p| (inp.parent.mz, apex_of(p))));
    let mut got = time("apex ms1", || apex_ms1_many(ix, inp.polarity, &reqs))?;
    let perr = match parent_at {
        Some(_) => got
            .pop()
            .flatten()
            .filter(|m| m.1.is_finite())
            .map(|m| ppm(m.1, inp.parent.mz)),
        None => None,
    };
    for (i, g) in own.into_iter().zip(got) {
        work[i].iso = g;
    }
    Ok((parent_scans, perr))
}

/// The rows worth interpreting (the filters hide the others into `registry`), each with its window in every file and the file where it is highest.
fn work_rows(
    t: &Aligned,
    facts: &[RowFacts],
    registry: &mut filters::Registry,
    apart: &Apart,
) -> Vec<Work> {
    let mut work: Vec<Work> = vec![];
    for (r, f) in facts.iter().enumerate() {
        match filters::first_hidden(f) {
            Some(i) if t.tp.status[r] != ST_PARENT => registry.hidden[i].push(t.id(r)),
            None if t.tp.status[r] == ST_TP || t.tp.status[r] == ST_UNEXPLAINED => {
                work.push(Work {
                    row: r,
                    limits: (0..t.n_files).map(|k| limits(t, r, k)).collect(),
                    best: best_file(t, r, apart),
                    scans: vec![],
                    iso: None,
                })
            }
            _ => {}
        }
    }
    work
}

/// The whole pass. `open(k)` gives the index of file `k` of the series; `infusions` the indexes of the files with the role `infusion` (none, one or
/// several: one tree of all their scans).
pub fn build<R: ReadAt>(
    inp: &Inputs,
    open: &mut dyn FnMut(usize) -> Res<Index<R>>,
    infusions: &mut [Index<R>],
    apart: Apart,
) -> Res<Output> {
    let t = inp.table;
    if t.tp.is_empty() {
        return Err("error.interp.noTp".into());
    }
    let mut facts = filters::row_facts(t);
    let mut registry = filters::Registry::default();
    let mut work = work_rows(t, &facts, &mut registry, &apart);
    let parent_row = (t.tp.parent_row != NO_PARENT).then_some(t.tp.parent_row as usize);
    let (mut parent_scans, mut perr) = (vec![], vec![None; t.n_files]);
    for (k, slot) in perr.iter_mut().enumerate() {
        if apart.has(k) {
            parent_scans.push(vec![]);
            continue;
        }
        let mut ix = time("open", || open(k))?;
        let (ps, pe) = read_file(&mut ix, k, inp, &mut work, parent_row)?;
        parent_scans.push(ps);
        *slot = pe;
    }
    let all_parent: Vec<Ms2Scan> = parent_scans.iter().flatten().cloned().collect();
    let dda = ms2link::pool_with(&all_parent, inp.link).consensus;
    let (nodes, entries, ctx, msn) =
        time("library", || tree::library_of(infusions, inp.parent, &dda))?;
    let cals: Vec<FileCal> = (0..t.n_files)
        .map(|k| {
            let mut e = fragment_errors(&parent_scans[k], &entries);
            e.extend(perr[k]);
            filters::calibrate(&e)
        })
        .collect();
    let hyps: Vec<&Hyp> = inp.hyps.iter().collect();
    let changes = Changes::of(inp, &hyps);
    let mut rows: Vec<RowInterp> = work
        .into_iter()
        .map(|w| {
            interpret(
                inp,
                (&hyps, &changes),
                &dda,
                &nodes,
                &entries,
                ctx.as_ref(),
                &cals,
                w,
                &mut registry,
                &mut facts,
            )
        })
        .collect();
    qc_evidence::attach(inp, open, apart.qc, &mut rows, (&dda, &nodes, &entries))?;
    registry.decoys = time("decoys", || {
        filters::table_decoys(inp.hyps, &t.mz, &t.tp.status, &facts)
    });
    report("interp");
    Ok(Output {
        rows,
        registry,
        cals,
        nodes,
        entries,
        n_files: t.n_files,
        link: inp.link.clone(),
        parent_ms2: dda,
        msn,
        infusions: infusions.len(),
    })
}

#[allow(clippy::too_many_arguments)]
fn interpret(
    inp: &Inputs,
    (hyps, changes): (&[&Hyp], &Changes),
    dda: &Consensus,
    nodes: &[LibNode],
    entries: &[LibNode],
    ctx: Option<&TreeCtx>,
    cals: &[FileCal],
    w: Work,
    registry: &mut filters::Registry,
    facts: &mut [RowFacts],
) -> RowInterp {
    let t = inp.table;
    let mz = t.mz[w.row];
    let Change {
        list: change,
        on,
        from,
        why,
    } = time("candidates", || changes.row(inp, hyps, w.row));
    // the isotopes, the mass error, the MS2 and the site speak of the reference ion: a change read on another ion says nothing on them
    let own = change.first().filter(|_| on.is_none());
    let iso = own.and_then(|c| w.iso.and_then(|i| edit::iso_check(&c.ion_formula, i.0)));
    let mz_obs = w.iso.filter(|i| i.1.is_finite()).map(|i| (i.1, w.best));
    let hidden = match (own, mz_obs) {
        (Some(c), Some((obs, k))) => {
            let theo = hyps
                .iter()
                .find(|h| {
                    mzlab_core::elements::parse_formula(&h.formula)
                        .is_ok_and(|f| mzlab_core::elements::fmt(&f) == c.neutral_formula)
                })
                .map_or(mz, |h| h.mz);
            let bad = filters::out_of_tolerance(ppm(obs, theo), &cals[k]);
            facts[w.row].mass_error = bad;
            bad.then_some("F5")
        }
        _ => None,
    };
    if hidden.is_some() {
        registry.hidden[4].push(t.id(w.row));
    }
    let pooled = time("pool", || ms2link::pool_with(&w.scans, inp.link));
    let mut files: Vec<_> = w.scans.iter().map(|s| s.file).collect();
    crate::sortc::slice_ord(&mut files);
    files.dedup();
    let files_with_ms2 = files.len();
    let delta = delta_mass(&inp.parent.neutral, own, mz, inp.parent.mz);
    let (vs_parent, tree) = time("compare", || {
        compare(inp, dda, nodes, entries, &w.scans, &pooled, mz, delta)
    });
    let (site, drawing) = time("position", || {
        position(inp, ctx, !dda.mz.is_empty(), &w.scans, &pooled, own, mz)
    });
    RowInterp {
        row: w.row,
        id: t.id(w.row),
        change,
        on,
        from,
        why,
        iso,
        mz_obs,
        scans: w.scans,
        files_with_ms2,
        pooled,
        vs_parent,
        tree,
        site,
        drawing,
        hidden,
        qc: None,
    }
}

/// The position of the change of a row and its drawing; none without the structure of the parent or a change.
fn position(
    inp: &Inputs,
    ctx: Option<&TreeCtx>,
    has_dda: bool,
    scans: &[Ms2Scan],
    pooled: &Pooled,
    change: Option<&Candidate>,
    mz: f64,
) -> (Option<SiteReport>, Option<Drawing>) {
    let (Some(smiles), Some(c)) = (inp.parent.smiles.as_deref(), change) else {
        return (None, None);
    };
    let Ok(tp) = parse_formula(&c.neutral_formula) else {
        return (None, None);
    };
    let facts = site::Facts {
        scans: scans.len(),
        clean: scans.iter().filter(|s| !s.chimeric).count(),
        isomers: match pooled.isomers {
            Isomers::Single => "single",
            Isomers::Separated(_) => "separated",
            Isomers::NotSeparated => "not_separated",
        },
        has_reference: ctx.is_some() || has_dda,
    };
    let pol = if inp.polarity < 0 { Pol::Neg } else { Pol::Pos };
    let rep = match site::candidates(smiles, &inp.parent.neutral, &tp) {
        Ok(cand) => {
            let cons = &pooled.consensus;
            let peaks: Vec<Peak> = cons
                .mz
                .iter()
                .zip(&cons.rel)
                .map(|(&mz, &inten)| Peak { mz, inten })
                .collect();
            let tree =
                ctx.and_then(|x| tree::tree_votes(x, &cand, inp.parent, c, cons, mz, inp.polarity));
            site::analyse(&cand, &peaks, pol, &facts, tree)
        }
        Err(reason) => site::undetermined(&c.delta, vec![reason]),
    };
    let drawing = drawing::drawing(smiles, &rep);
    (Some(rep), Some(drawing))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compare(
    inp: &Inputs,
    dda: &Consensus,
    nodes: &[LibNode],
    entries: &[LibNode],
    scans: &[Ms2Scan],
    pooled: &Pooled,
    mz: f64,
    delta: f64,
) -> (Option<VsParent>, Vec<NodeState>) {
    let c = &pooled.consensus;
    if c.mz.is_empty() {
        return (None, vec![]);
    }
    let mut v = VsParent::default();
    let dda_cmp = (!dda.mz.is_empty())
        .then(|| comparison::against_dda((&dda.mz, &dda.rel, inp.parent.mz), (&c.mz, &c.rel, mz)))
        .flatten();
    if let Some((comp, e, s, l)) = dda_cmp {
        (v.cos_mod, v.entropy, v.equal, v.shifted, v.losses) =
            (comp.cos_total(), comp.ent_total(), e, s, l);
        v.reference = if entries.is_empty() { "dda" } else { "both" };
    } else if !entries.is_empty() {
        v.reference = "infusion";
    }
    if !entries.is_empty() {
        let (e, s) = comparison::by_formula(&c.mz, entries, delta);
        (v.formula_equal, v.formula_shifted) = (e, s);
    }
    let range = scans
        .iter()
        .filter(|s| !s.chimeric)
        .find_map(|s| s.scan_range);
    let tree = tree::states(nodes, &c.mz, delta, range, mz);
    (
        if v.reference.is_empty() {
            None
        } else {
            Some(v)
        },
        tree,
    )
}

impl RowInterp {
    pub fn isomers(&self) -> &'static str {
        match self.pooled.isomers {
            Isomers::Single => "single",
            Isomers::Separated(_) => "separated",
            Isomers::NotSeparated => "not_separated",
        }
    }
}
