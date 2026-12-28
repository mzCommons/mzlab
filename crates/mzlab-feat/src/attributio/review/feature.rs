// Ported from Attributio src/attributio/review/build.py (_feature, _finish_candidates, _purity_block).
//! The review of one feature: candidate structures and how much of the MS2 each explains, the reference spectra (library exact and analog, the hits of
//! the pipeline tools), the raw proofs and the purity of the MS2, ending in the tier of `propose`. Everything the file systems hold (the MGF block, the
//! libraries, the raw scans) arrives through the arguments; a missing piece is "not available", never an error.

use super::explain::{explain, fmt_formula, parse_formula, prep_ms2, Explanation, Formula};
use super::isotopes::{pattern, round_to};
use super::libraries::LibraryIndex;
use super::matching::{match_spectra, Ms2};
use super::proposal::{Alternative, Best, Evidence, Proposal, PurityEvidence, RawEvidence};
use super::propose::{propose, MgfBlock, ProposeInput};
use super::purity::{
    badge, impossible_losses, isolation_purity, low_information, unexplained, CandidateScores,
    CoelRow,
};
use super::raw::{best_scan, coelution, ms1_metrics, RawSource, ScanInfo};
use super::refs::{
    add_tool_refs, finish_refs, library_refs, opt_text, quantised, tool_hits, RefIn, Scored,
};
use super::settings::ReviewSettings;
use super::sources::{GnpsHit, SiriusHit};
use super::structures::{block_of, structures_of, Structures};
use crate::attributio::annotate::Feature;
use crate::sortc::SortC;

/// What the review reads from the outside.
pub struct Env<'a, R: RawSource, S: Structures> {
    pub s: &'a ReviewSettings,
    pub lib: &'a LibraryIndex,
    pub st: &'a S,
    pub raw: &'a R,
}

/// The inputs of one feature: its MS2 block and the hits the pipeline tools gave it.
#[derive(Default)]
pub struct Inputs<'a> {
    pub mgf: Option<&'a MgfBlock>,
    pub sirius: Vec<&'a SiriusHit>,
    pub gnps: Vec<&'a GnpsHit>,
}

/// A candidate structure (or just a formula) with the explanation of the spectrum it gives.
struct Cand {
    label: &'static str,
    smiles: Option<String>,
    fd: Option<Formula>,
    ex: Explanation,
    fits: bool,
    key: (bool, bool, f64),
}

fn candidates<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    f: &Feature,
    exp: (&[f64], &[f64]),
) -> Vec<Cand> {
    let (s, mz) = (env.s, f.mz.unwrap_or(f64::NAN));
    let library_first = f.level == 2
        || [
            "expert review",
            "isomers not discriminated",
            "name conflict",
            "diagnostic evidence",
        ]
        .contains(&f.level_basis.as_str());
    let mut c: Vec<Cand> = Vec::new();
    for (label, smi) in structures_of(f) {
        let Some(fd) = env.st.formula(&smi) else {
            continue;
        };
        let ex = explain(Some(&fd), mz, &f.pol, exp, s);
        let fits = ex.fits(s);
        let key = (fits, (label == "library") == library_first, ex.frac_expl);
        c.push(Cand {
            label,
            smiles: Some(smi),
            fd: Some(fd),
            ex,
            fits,
            key,
        });
    }
    if c.is_empty() {
        let fd = [&f.csi.formula, &f.mzlib.formula]
            .iter()
            .find_map(|x| opt_text(x))
            .map(|t| parse_formula(&t));
        let ex = explain(fd.as_ref(), mz, &f.pol, exp, s);
        c.push(Cand {
            label: "neutral formula",
            smiles: None,
            fd,
            ex,
            fits: false,
            key: (false, false, 0.0),
        });
    }
    c.sortc_by(|a, b| {
        b.key.0.cmp(&a.key.0).then(b.key.1.cmp(&a.key.1)).then(
            b.key
                .2
                .partial_cmp(&a.key.2)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    c
}

/// The MS2 peaks without the precursor's own 13C isotopologues.
fn without_precursor_isotopes(mz: &[f64], it: &[f64], prec: f64) -> (Vec<f64>, Vec<f64>) {
    let keep: Vec<usize> = (0..mz.len())
        .filter(|&i| {
            (1..=3).all(|k| {
                (mz[i] - (prec + k as f64 * mzlab_core::elements::C13_STEP)).abs()
                    > f64::max(0.005, prec * 1e-5)
            })
        })
        .collect();
    (
        keep.iter().map(|&i| mz[i]).collect(),
        keep.iter().map(|&i| it[i]).collect(),
    )
}

fn raw_evidence<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    blk: &MgfBlock,
    f: &Feature,
    ion: Option<&Formula>,
) -> Option<(RawEvidence, Option<super::raw::ScanInfo>)> {
    if blk.srcs.is_empty() {
        return None;
    }
    let rt = round_to(f.rt.unwrap_or(f64::NAN), 3);
    let (file, scan) = best_scan(env.raw, &blk.srcs, rt, &[])?;
    let info = env.raw.scan_info(&file, scan)?;
    let ms1 = ms1_metrics(Some(&info), f.mz.unwrap_or(f64::NAN), ion, env.s);
    let ev = RawEvidence {
        file,
        scan,
        low: info.low,
        high: info.high,
        target: info.target,
        lo: info.lo,
        hi: info.hi,
        ms1,
    };
    Some((ev, Some(info)))
}

/// The purity block: isolation window, co-elution, unexplained signal, impossible losses, the three-state badge.
#[allow(clippy::too_many_arguments)]
fn purity_block<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    f: &Feature,
    ion: Option<&Formula>,
    info: Option<&ScanInfo>,
    scan: Option<(&str, i64)>,
    exp_q: &Ms2,
    explained: &[bool],
    refs: &[Scored],
    imposs: Vec<super::purity::Impossible>,
) -> Option<PurityEvidence> {
    let s = env.s;
    let mz = f.mz.unwrap_or(f64::NAN);
    let iso = info.filter(|i| !i.ms1_mz.is_empty()).and_then(|i| {
        let sticks = ion.map(|x| pattern(x, &f.pol, 1e-3));
        isolation_purity(
            &i.ms1_mz,
            &i.ms1_it,
            mz,
            i.target,
            i.lo,
            i.hi,
            sticks.as_deref().filter(|v| !v.is_empty()),
            &f.pol,
            10.0,
            0.10,
        )
    });
    let best = refs
        .iter()
        .find(|x| x.r.scores.is_some() && x.r.kind == "exact")
        .or_else(|| refs.iter().find(|x| x.r.scores.is_some()));
    let unexpl = if exp_q.mz.is_empty() {
        None
    } else if let Some(b) = best.and_then(|b| b.spec.as_ref().map(|sp| (b, sp))) {
        let shift = b.0.r.dm.unwrap_or(0.0);
        let pairs = match_spectra(exp_q, b.1, s.tol_da, shift, None).pairs;
        let mut matched = vec![false; exp_q.mz.len()];
        pairs.iter().for_each(|p| matched[p.0] = true);
        Some(round_to(
            unexplained(&exp_q.it, explained, Some(&matched)),
            3,
        ))
    } else {
        Some(round_to(unexplained(&exp_q.it, explained, None), 3))
    };
    let coel: Vec<CoelRow> = iso
        .as_ref()
        .map_or(vec![], |i| coelution_rows(env, i, scan, mz));
    let bq: Option<&CandidateScores> = best.and_then(|b| b.r.scores.as_ref());
    let b = badge(iso.as_ref(), &coel, unexpl, &imposs, bq);
    let li = low_information(bq, 3);
    (iso.is_some() || !coel.is_empty() || unexpl.is_some() || !imposs.is_empty()).then(|| {
        PurityEvidence {
            purity: iso.as_ref().and_then(|i| i.purity),
            prec_int: iso.as_ref().map(|i| i.prec_int),
            co: coel
                .iter()
                .map(|c| (c.mz, c.rel, "contaminant".to_string(), c.offset, c.r))
                .collect(),
            unexplained: unexpl,
            imposs,
            badge: b.state.to_string(),
            badge_reasons: b.reasons,
            low_information: li.map(|l| l.low),
        }
    })
}

/// Co-isolated contaminants with the apex offset and correlation of their XIC against the precursor's (none when the raw data gives no XIC).
fn coelution_rows<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    iso: &super::purity::IsolationPurity,
    scan: Option<(&str, i64)>,
    mz: f64,
) -> Vec<CoelRow> {
    let cont: Vec<&super::purity::CoIon> =
        iso.co.iter().filter(|c| c.kind == "contaminant").collect();
    let xic = scan.and_then(|(file, sc)| {
        let rt = env.raw.scan_rt(file, sc)?;
        let mzs: Vec<f64> = std::iter::once(mz)
            .chain(cont.iter().map(|c| c.mz))
            .collect();
        env.raw.xic(file, rt, env.s.coelution_half_min, &mzs)
    });
    cont.iter()
        .enumerate()
        .map(|(k, c)| {
            let ce = xic
                .as_ref()
                .and_then(|(rt, tr)| coelution(rt, tr.first()?, tr.get(k + 1)?));
            CoelRow {
                mz: c.mz,
                rel: c.rel,
                r: ce.as_ref().map(|x| x.r),
                offset: ce.map(|x| x.offset),
            }
        })
        .collect()
}

fn alternatives(c: &[Cand], st: &impl Structures) -> Vec<Alternative> {
    c.iter()
        .map(|c| Alternative {
            label: c.label.to_string(),
            formula: c.fd.as_ref().map(fmt_formula),
            adduct: c.ex.adduct.clone(),
            ppm: Some(c.ex.ion_ppm)
                .filter(|p| p.is_finite())
                .map(|p| round_to(p, 2)),
            n_expl: c.ex.n_expl,
            frac: round_to(c.ex.frac_expl, 3),
            fits: c.fits,
            ik1: c.smiles.as_deref().and_then(|x| st.ik1(x)),
        })
        .collect()
}

/// The losses of the MS2 that no molecule can give: the cleaned peaks, plus those of the raw block above the precursor (without its own isotopes).
fn losses_of(
    b: &MgfBlock,
    e_mz: &[f64],
    e_it: &[f64],
    prec: f64,
) -> Vec<super::purity::Impossible> {
    let (um, ui) = without_precursor_isotopes(&b.mz, &b.it, prec);
    let above: Vec<usize> = (0..um.len()).filter(|&i| um[i] > prec + 0.5).collect();
    let mz_all: Vec<f64> = e_mz
        .iter()
        .cloned()
        .chain(above.iter().map(|&i| um[i]))
        .collect();
    let it_all: Vec<f64> = e_it
        .iter()
        .cloned()
        .chain(above.iter().map(|&i| ui[i]))
        .collect();
    let base = e_it.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    impossible_losses(
        &mz_all,
        &it_all,
        prec,
        0.05,
        0.005,
        Some(if base.is_finite() { base } else { 1.0 }),
    )
}

/// What `propose` reads of the feature: the explanation of the primary structure, the isotopes of the raw data and the best references.
fn propose_input(
    f: &Feature,
    ex: &Explanation,
    n_peaks: usize,
    raw: Option<&RawEvidence>,
    scored: &[Scored],
) -> ProposeInput {
    let exact: Vec<&Scored> = scored
        .iter()
        .filter(|c| c.r.kind == "exact" && c.r.cos_vis.is_some())
        .collect();
    let same = exact.iter().find(|c| c.r.same);
    let others: Vec<&&Scored> = exact.iter().filter(|c| !c.r.same).collect();
    let m1 = raw.and_then(|r| r.ms1.as_ref());
    let pk = [f.spec.peaks, f.gnps.peaks, f.mzlib.peaks]
        .into_iter()
        .flatten()
        .fold(f64::NEG_INFINITY, f64::max);
    let r3 = |v: f64| Some(round_to(v, 3)).filter(|x| x.is_finite());
    ProposeInput {
        level: f.level,
        level_sub: f.level_sub.clone(),
        adduct: ex.adduct.clone(),
        ion_ppm: round_to(ex.ion_ppm, 2),
        n_expl: ex.n_expl as i64,
        n_peaks: n_peaks as i64,
        frac_expl: ex.frac_expl,
        decoy_frac: ex.decoy_frac,
        level_basis: f.level_basis.clone(),
        lib_peaks: if pk.is_finite() { pk as i64 } else { 0 },
        iso_ok: m1.and_then(|m| m.iso_ok),
        obs1: m1.and_then(|m| r3(m.obs1)),
        th1: m1.and_then(|m| r3(m.th1)),
        obs2: m1.and_then(|m| r3(m.obs2)),
        th2: m1.and_then(|m| r3(m.th2)),
        chim_n: m1.map(|m| m.chim_n as i64),
        chim_max: m1.and_then(|m| r3(m.chim_max)),
        ref_cos_vis: same.and_then(|c| c.r.cos_vis),
        ref_matched_vis: same.map(|c| c.r.matched_vis),
        other_best: others.first().and_then(|c| c.r.cos_vis),
        other_refs: others
            .iter()
            .take(2)
            .map(|c| {
                format!(
                    "{} ({}) cos_vis {:.2}/{}",
                    c.r.name,
                    c.r.library
                        .clone()
                        .unwrap_or_else(|| "mzMine library".to_string()),
                    c.r.cos_vis.unwrap_or(0.0),
                    c.r.matched_vis
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
    }
}

/// The library references of the spectrum `(m/z, intensity, precursor)`; none without a spectrum.
fn refs_of<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    pol: &str,
    (mz, it, prec): (&[f64], &[f64], f64),
    ex: &Explanation,
    low: Option<f64>,
    ik1: &Option<String>,
) -> Vec<RefIn> {
    if mz.is_empty() {
        return Vec::new();
    }
    let fadd = ex.fits(env.s).then(|| ex.adduct.clone()).flatten();
    let spectrum = Ms2 {
        mz: mz.to_vec(),
        it: it.to_vec(),
        prec,
    };
    library_refs(env, pol, &spectrum, low, fadd.as_deref(), ik1)
}

/// The structure the proposal stands on.
fn best_of(prim: &Cand, ik1: Option<String>) -> Best {
    let ex = &prim.ex;
    Best {
        structure_from: prim.label.to_string(),
        formula: prim.fd.as_ref().map(fmt_formula),
        smiles: prim.smiles.clone(),
        ik1,
        adduct: ex.adduct.clone(),
        ion_formula: ex.ion_formula.clone(),
        ion_ppm: Some(ex.ion_ppm)
            .filter(|p| p.is_finite())
            .map(|p| round_to(p, 2)),
    }
}

/// What the proposal shows: the counts of the spectrum `exp`, its explanation, the raw scan, the references and the purity.
#[allow(clippy::too_many_arguments)]
fn evidence_of(
    s: &ReviewSettings,
    f: &Feature,
    inp: &Inputs,
    (e_mz, e_it): (&[f64], &[f64]),
    (ex, exp_q, low): (&Explanation, &Ms2, Option<f64>),
    raw: Option<(RawEvidence, Option<ScanInfo>)>,
    scored: Vec<Scored>,
    purity: Option<PurityEvidence>,
) -> Evidence {
    let pim = inp
        .mgf
        .map(|b| super::propose::precursor_in_ms2(&b.mz, &b.it, exp_q.prec, 10.0, 0.01));
    Evidence {
        n_peaks: e_mz.len(),
        n_raw_peaks: inp.mgf.map_or(0, |b| b.mz.len()),
        n_explained: ex.n_expl,
        frac_explained: round_to(ex.frac_expl, 3),
        decoy_frac: round_to(ex.decoy_frac, 3),
        precursor_present: pim.as_ref().is_some_and(|p| p.present),
        precursor_rel: pim.and_then(|p| p.prec_rel),
        raw: raw.map(|r| r.0),
        view: Some(super::view::build(
            e_mz, e_it, ex, exp_q, &scored, low, s, &f.pol,
        )),
        references: scored.into_iter().map(|x| x.r).collect(),
        purity,
    }
}

/// The proposal of the review for one feature.
pub fn review_feature<R: RawSource, S: Structures>(
    env: &Env<R, S>,
    f: &Feature,
    inp: &Inputs,
) -> Proposal {
    let s = env.s;
    let mz = f.mz.unwrap_or(f64::NAN);
    let (e_mz, e_it) = match inp.mgf {
        Some(b) => {
            let (m, i, _) = prep_ms2(&b.mz, &b.it, b.prec, s.rel_min);
            (m, i)
        }
        None => (vec![], vec![]),
    };
    let prec = inp.mgf.map_or(mz, |b| b.prec);
    let mut cands = candidates(env, f, (&e_mz, &e_it));
    let prim = cands.remove(0);
    let ex = &prim.ex;
    // the key of another source would call a reference the same structure when it is not
    let my_ik = match prim.smiles.as_deref() {
        Some(x) => env.st.ik1(x).or_else(|| block_of(f, x)),
        None => opt_text(&f.inchikey_skeleton),
    };
    let raw = inp
        .mgf
        .and_then(|b| raw_evidence(env, b, f, ex.ion.as_ref()));
    let low = raw.as_ref().map(|r| r.0.low);
    let (exp_mz, exp_it) = quantised(&e_mz, &e_it, s.exp_decimals as i32);
    let exp_q = Ms2 {
        mz: exp_mz,
        it: exp_it,
        prec,
    };
    let explained = ex.explained_mask();
    let mut refs = refs_of(env, &f.pol, (&e_mz, &e_it, prec), ex, low, &my_ik);
    add_tool_refs(env.lib, &mut refs, tool_hits(f, inp, prec, s));
    let scored = finish_refs(env, refs, &exp_q, low, &my_ik, &explained);
    let imposs = match inp.mgf {
        Some(b) => losses_of(b, &e_mz, &e_it, prec),
        None => vec![],
    };
    let info = raw.as_ref().and_then(|r| r.1.as_ref());
    let purity = purity_block(
        env,
        f,
        ex.ion.as_ref(),
        info,
        raw.as_ref().map(|r| (r.0.file.as_str(), r.0.scan)),
        &exp_q,
        &explained,
        &scored,
        imposs,
    );
    let pi = propose_input(f, ex, e_mz.len(), raw.as_ref().map(|r| &r.0), &scored);
    let t = propose(&pi, s);
    Proposal {
        pol: f.pol.clone(),
        id: f.id,
        class: t.tier.to_string(),
        proposed: t.proposed.to_string(),
        reasons: t.reasons,
        best: best_of(&prim, my_ik),
        alternatives: alternatives(&cands, env.st),
        evidence: evidence_of(
            env.s,
            f,
            inp,
            (&e_mz, &e_it),
            (ex, &exp_q, low),
            raw,
            scored,
            purity,
        ),
    }
}
