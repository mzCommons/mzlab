//! The reference spectra of a reviewed feature: the entries of the libraries (exact and analog) and the hits of the pipeline tools, scored against the
//! experimental spectrum as the page holds both.

use super::feature::{Env, Inputs};
use super::isotopes::round_to;
use super::libraries::{LibRecord, LibraryIndex, Ref};
use super::matching::{compare, delta_formulas, Ms2};
use super::proposal::{Reference, ToolRef};
use super::purity::candidate_scores;
use super::raw::RawSource;
use super::settings::ReviewSettings;
use super::structures::Structures;
use super::tsv::Cell;
use crate::attributio::annotate::Feature;
use crate::sortc::SortC;
use std::collections::HashMap;

fn text(c: &Cell) -> Option<String> {
    match c {
        Cell::Str(s) if !s.trim().is_empty() && s.to_lowercase() != "nan" => Some(s.clone()),
        _ => None,
    }
}

pub(super) fn opt_text(s: &Option<String>) -> Option<String> {
    s.as_ref()
        .filter(|s| !s.trim().is_empty() && s.to_lowercase() != "nan")
        .cloned()
}

/// A reference being collected: a spectrum of the libraries (with its row) or a hit of a tool whose spectrum is not in them.
pub(super) struct RefIn {
    origin: &'static str,
    lib: Option<Ref>,
    sc: Option<(f64, f64, usize, usize, usize)>,
    tools: Vec<ToolHit>,
    uses_id: Option<String>,
}

#[derive(Clone)]
pub(super) struct ToolHit {
    tool: &'static str,
    kind: String,
    ref_id: Option<String>,
    name: Option<String>,
    score: Option<f64>,
    shared: Option<f64>,
    ref_prec: Option<f64>,
    adduct: Option<String>,
    ik1: Option<String>,
    smiles: Option<String>,
    library: Option<String>,
    entry: Option<String>,
}

fn ik1_of(inchikey: &str) -> Option<String> {
    let k = inchikey.trim().to_uppercase();
    (k.chars().count() >= 14).then(|| k.chars().take(14).collect())
}

/// The tool hits of a feature in the order of the reference tool: SIRIUS, GNPS2, mzMine.
pub(super) fn tool_hits(f: &Feature, inp: &Inputs, prec: f64, s: &ReviewSettings) -> Vec<ToolHit> {
    let mut out = Vec::new();
    for h in &inp.sirius {
        out.push(ToolHit {
            tool: "SIRIUS",
            kind: h.kind.to_string(),
            ref_id: Some(h.ref_id.clone()).filter(|r| !r.is_empty()),
            name: text(&h.name),
            score: h.similarity.map(|v| round_to(v, 3)),
            shared: h.shared,
            ref_prec: h.ref_prec,
            adduct: h.adduct.clone(),
            ik1: h.ik1.clone(),
            smiles: text(&h.smiles),
            library: None,
            entry: None,
        });
    }
    for h in &inp.gnps {
        let exact = h
            .mass_diff
            .is_none_or(|m| m.abs() <= prec * s.exact_ppm * 1e-6);
        out.push(ToolHit {
            tool: "GNPS2",
            kind: if exact { "exact" } else { "analog" }.to_string(),
            ref_id: text(&h.ref_id),
            name: Some(h.name.clone()),
            score: h.score.map(|v| round_to(v, 3)),
            shared: h.shared,
            ref_prec: h.ref_prec,
            adduct: text(&h.adduct),
            ik1: None,
            smiles: text(&h.smiles),
            library: text(&h.library),
            entry: None,
        });
    }
    if let Some(name) = opt_text(&f.mzlib.name) {
        out.extend(mzmine_hits(f, name));
    }
    out
}

fn mzmine_hits(f: &Feature, name: String) -> Vec<ToolHit> {
    let m = &f.mzlib;
    let ik1 = m
        .inchikey
        .as_deref()
        .and_then(|k| Some(k.chars().take(14).collect::<String>()).filter(|k| !k.is_empty()));
    let mk = |id: Option<String>, entry: Option<String>| ToolHit {
        tool: "mzMine",
        kind: "exact".to_string(),
        ref_id: id,
        name: Some(name.clone()),
        score: m.score.map(|v| round_to(v, 3)),
        shared: m.peaks,
        ref_prec: m.precursor_mz,
        adduct: opt_text(&m.adduct),
        ik1: ik1.clone(),
        smiles: opt_text(&m.smiles),
        library: None,
        entry,
    };
    // the entry and the USI of the hit are not columns of the typed evidence: the name stands for both
    vec![mk(None, None)]
}

/// The experimental spectrum as the page holds it (rounded m/z, intensities to four digits).
pub(super) fn quantised(mz: &[f64], it: &[f64], decimals: i32) -> (Vec<f64>, Vec<f64>) {
    (
        mz.iter().map(|&m| round_to(m, decimals)).collect(),
        it.iter().map(|&v| super::purity::sig4(v)).collect(),
    )
}

/// The reference peaks written into the page: at least `rel_min` of the base peak (taken below the precursor − 0.5, as the cosine does).
fn page_peaks(mz: &[f64], it: &[f64], prec: f64, rel_min: f64) -> Vec<usize> {
    let below: Vec<f64> = (0..mz.len())
        .filter(|&i| mz[i] < prec - 0.5)
        .map(|i| it[i])
        .collect();
    let base = if below.is_empty() {
        it.iter().cloned().fold(0.0, f64::max)
    } else {
        below.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
    };
    (0..mz.len()).filter(|&i| it[i] >= rel_min * base).collect()
}

fn same_structure(my_ik: &Option<String>, ik1: &Option<String>) -> bool {
    matches!((my_ik, ik1), (Some(a), Some(b)) if a == b)
}

/// The library references of the feature: exact (best `top_n`, same structure first at equal cosine) and analogs (best `top_n`).
pub(super) fn library_refs<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    pol: &str,
    exp: &Ms2,
    low: Option<f64>,
    fadd: Option<&str>,
    my_ik: &Option<String>,
) -> Vec<RefIn> {
    let s = env.s;
    let mut exact: Vec<(super::matching::Comparison, Ref)> = env
        .lib
        .exact(exp.prec, pol, s.precursor_ppm, fadd)
        .into_iter()
        .map(|r| (compare(exp, &env.lib.ms2(r), s.tol_da, low, 0.0), r))
        .collect();
    exact.sortc_by(|a, b| {
        b.0.cos_vis
            .total_cmp(&a.0.cos_vis)
            .then(b.0.cos.total_cmp(&a.0.cos))
    });
    let mut seen: Vec<String> = Vec::new();
    let mut refs: Vec<RefIn> = Vec::new();
    for (c, r) in exact {
        let entry = env.lib.record(r).entry.clone();
        if !entry.is_empty() && seen.contains(&entry) {
            continue;
        }
        seen.push(entry);
        refs.push(RefIn {
            origin: "library",
            lib: Some(r),
            sc: Some((c.cos_vis, c.cos, 0, 0, 0)),
            tools: vec![],
            uses_id: None,
        });
    }
    refs.sortc_by(|a, b| {
        let key = |x: &RefIn| {
            let r = x.lib.expect("library reference");
            (
                -round_to(x.sc.map_or(0.0, |c| c.0), 3),
                !(my_ik.is_some() && ik1_of(&env.lib.record(r).inchikey) == *my_ik),
            )
        };
        let (ka, kb) = (key(a), key(b));
        ka.0.total_cmp(&kb.0).then(ka.1.cmp(&kb.1))
    });
    refs.truncate(s.top_n as usize);
    let mut analogs: Vec<(f64, f64, RefIn)> = Vec::new();
    for r in env.lib.analog_candidates(
        exp,
        pol,
        s.analog_window_da,
        s.analog_prefilter as usize,
        s.exact_ppm,
    ) {
        let dm = exp.prec - env.lib.record(r).prec;
        if dm.abs() < s.analog_min_shift_da {
            continue;
        }
        let c = compare(exp, &env.lib.ms2(r), s.tol_da, low, dm);
        analogs.push((
            c.cos_vis,
            c.cos,
            RefIn {
                origin: "library-analog",
                lib: Some(r),
                sc: None,
                tools: vec![],
                uses_id: None,
            },
        ));
    }
    analogs.sortc_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)));
    refs.extend(analogs.into_iter().take(s.top_n as usize).map(|a| a.2));
    refs
}

/// Adds the tool hits to the references: a hit on a spectrum already listed joins it; else the spectrum is looked up by entry in the libraries.
pub(super) fn add_tool_refs(
    lib: &LibraryIndex,
    refs: &mut Vec<RefIn>,
    hits: Vec<ToolHit>,
) -> Vec<ToolHit> {
    let mut by_entry: HashMap<String, usize> = HashMap::new();
    for (i, r) in refs.iter().enumerate() {
        if let Some(x) = r
            .lib
            .map(|x| &lib.record(x).entry)
            .filter(|e| !e.is_empty())
        {
            by_entry.entry(x.clone()).or_insert(i);
        }
    }
    let mut kept = Vec::new();
    for h in hits {
        let rid = h.ref_id.clone();
        if let Some(&i) = rid.as_ref().and_then(|r| by_entry.get(r)) {
            refs[i].tools.push(h.clone());
            kept.push(h);
            continue;
        }
        let found = rid
            .as_deref()
            .and_then(|r| lib.find_entry(r))
            .or_else(|| h.entry.as_deref().and_then(|e| lib.find_entry(e)));
        let origin = RefIn {
            origin: "tool",
            lib: found,
            sc: None,
            tools: vec![h.clone()],
            uses_id: rid,
        };
        if let Some(r) = found {
            by_entry.insert(lib.record(r).entry.clone(), refs.len());
        }
        refs.push(origin);
        kept.push(h);
    }
    kept
}

pub(super) struct Scored {
    pub(super) r: Reference,
    pub(super) spec: Option<Ms2>,
}

/// The precursor of a reference and its distance from the one of the feature.
struct Shift {
    prec: Option<f64>,
    dm: f64,
    analog: bool,
}

/// The precursor of the library record, or the one the tool gives; an exact hit without one has that of the feature.
fn shift_of(
    record: Option<&LibRecord>,
    tool: Option<&ToolHit>,
    prec: f64,
    s: &ReviewSettings,
) -> Shift {
    let rprec = record
        .map(|m| m.prec)
        .or(tool.and_then(|t| t.ref_prec))
        .filter(|p| p.is_finite() && *p != 0.0)
        .or((tool.map_or("exact", |t| t.kind.as_str()) == "exact").then_some(prec));
    let dm = rprec.map_or(0.0, |p| prec - p);
    Shift {
        prec: rprec,
        dm,
        analog: rprec.is_some()
            && dm.abs() > prec * s.exact_ppm * 1e-6
            && dm.abs() >= s.analog_min_shift_da,
    }
}

/// The library a tool hit comes from, for a hit whose spectrum is not in the libraries of the review.
fn tool_library(t: &ToolHit) -> String {
    match t.tool {
        "SIRIUS" => "SIRIUS database (by USI)".to_string(),
        "GNPS2" => t
            .library
            .clone()
            .unwrap_or_else(|| "GNPS library (by USI)".to_string()),
        "mzMine" => "mzMine library".to_string(),
        other => other.to_string(),
    }
}

/// A reference before its spectrum is scored: every field from the library record, else from the first tool that found it.
fn describe<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    c: &RefIn,
    shift: &Shift,
    my_ik: &Option<String>,
) -> Reference {
    let tool = c.tools.first();
    let record = c.lib.map(|r| env.lib.record(r));
    let written = |f: fn(&LibRecord) -> &String| record.map(f).filter(|x| !x.is_empty()).cloned();
    let smiles = written(|m| &m.smiles).or(tool.and_then(|t| t.smiles.clone()));
    let ik1 = record
        .and_then(|m| ik1_of(&m.inchikey))
        .or(tool.and_then(|t| t.ik1.clone()))
        .or_else(|| smiles.as_deref().and_then(|x| env.st.ik1(x)));
    Reference {
        origin: c.origin.to_string(),
        library: match c.lib {
            Some(x) => Some(env.lib.files[x.file].label.clone()),
            None => tool.map(tool_library),
        },
        entry: written(|m| &m.entry).or(c.uses_id.clone()),
        name: written(|m| &m.name)
            .or(tool.and_then(|t| t.name.clone()))
            .unwrap_or_else(|| "(unnamed)".to_string()),
        same: same_structure(my_ik, &ik1),
        ik1,
        smiles,
        prec: shift.prec.map(|p| round_to(p, 5)),
        adduct: written(|m| &m.adduct).or(tool.and_then(|t| t.adduct.clone())),
        kind: if shift.analog { "analog" } else { "exact" }.to_string(),
        dm: shift.analog.then(|| round_to(shift.dm, 5)),
        dm_ppm: shift.prec.map(|p| round_to(shift.dm / p * 1e6, 1)),
        dm_formulas: if shift.analog {
            delta_formulas(shift.dm, env.s.delta_formula_mda, 5)
                .into_iter()
                .map(|d| d.label)
                .collect()
        } else {
            vec![]
        },
        tools: c
            .tools
            .iter()
            .map(|t| ToolRef {
                tool: t.tool.to_string(),
                kind: t.kind.clone(),
                score: t.score,
                shared: t.shared,
                ref_id: t.ref_id.clone(),
            })
            .collect(),
        cos: None,
        cos_vis: None,
        matched: 0,
        matched_vis: 0,
        n_shifted: 0,
        available: c.lib.is_some(),
        scores: None,
    }
}

/// The spectrum of a library reference as the page holds it, with the precursor `prec`.
fn page_spectrum(m: &Ms2, prec: f64, decimals: i32) -> Ms2 {
    let mut o = page_peaks(&m.mz, &m.it, prec, 0.01);
    o.sortc_by(|&a, &b| m.mz[a].total_cmp(&m.mz[b]));
    let (mz, it) = quantised(
        &o.iter().map(|&i| m.mz[i]).collect::<Vec<_>>(),
        &o.iter().map(|&i| m.it[i]).collect::<Vec<_>>(),
        decimals,
    );
    Ms2 { mz, it, prec }
}

/// Scores every reference on the spectra as the page holds them and orders them: exact first, then by cos_vis, same structure first.
pub(super) fn finish_refs<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    refs: Vec<RefIn>,
    exp_q: &Ms2,
    low: Option<f64>,
    my_ik: &Option<String>,
    explained: &[bool],
) -> Vec<Scored> {
    let s = env.s;
    let prec = exp_q.prec;
    let mut out: Vec<Scored> = Vec::new();
    for c in refs {
        let record = c.lib.map(|r| env.lib.record(r));
        let shift = shift_of(record, c.tools.first(), prec, s);
        let mut r = describe(env, &c, &shift, my_ik);
        let mut spec = None;
        if let Some(lib) = c.lib.filter(|_| !exp_q.mz.is_empty()) {
            let rp = shift.prec.unwrap_or(prec);
            let rq = page_spectrum(&env.lib.ms2(lib), rp, s.ref_decimals as i32);
            let dm = if shift.analog { shift.dm } else { 0.0 };
            let sc = compare(exp_q, &rq, s.tol_da, low, dm);
            r.cos = Some(round_to(sc.cos, 4));
            r.cos_vis = Some(round_to(sc.cos_vis, 4));
            r.matched = sc.matched as i64;
            r.matched_vis = sc.matched_vis as i64;
            r.n_shifted = sc.n_shifted as i64;
            r.scores = Some(candidate_scores(exp_q, &rq, s.tol_da, low, dm, explained));
            spec = Some(rq);
        }
        out.push(Scored { r, spec });
    }
    let mut seen: Vec<(String, String)> = Vec::new();
    out.retain(|x| {
        let k = (
            x.r.entry.clone().unwrap_or_default() + &x.r.name,
            x.r.kind.clone(),
        );
        let new = !seen.contains(&k);
        seen.push(k);
        new
    });
    out.sortc_by(|a, b| {
        let ka = (a.r.kind != "exact", -a.r.cos_vis.unwrap_or(-1.0), !a.r.same);
        let kb = (b.r.kind != "exact", -b.r.cos_vis.unwrap_or(-1.0), !b.r.same);
        ka.0.cmp(&kb.0)
            .then(ka.1.total_cmp(&kb.1))
            .then(ka.2.cmp(&kb.2))
    });
    out
}
