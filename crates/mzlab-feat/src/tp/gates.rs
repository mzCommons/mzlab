//! The gates of the view of the products (see `tp`): formed, not in source, explained. Each one writes the status and the notes of the rows it touches.

use mzlab_core::error::{Error, Result};

use super::*;
use crate::evid::match_hypotheses_for;
use crate::evid::parent_at::{places, t0_files, Place};
use crate::hypo::{SRC_CLEAVAGE, SRC_IMPORTED, SRC_NETWORK, SRC_RULE};

/// Neutral losses by which an in-source fragment can differ from an accepted product (H2O, NH3, CO, 2 H2O, CO2, CH3OH, C2H4, HCOOH), Da.
const LOSSES: [f64; 8] = [
    18.010565, 17.026549, 27.994915, 36.02113, 43.989829, 32.026215, 28.0313, 46.005479,
];

/// Window of the parent in the table: 5 ppm (on the unit axis, `params.ppm < 0`, the offset the Dig accepts, in Da) and 0.3 min, the nearest in m/z
/// among the best places (`parent_at::places`).
pub(super) fn parent_place(inp: &TpInputs) -> Option<Place> {
    let (mz, rt) = inp.parent;
    let t = inp.aligned;
    let tol = if inp.params.ppm < 0.0 {
        crate::tp_block::OFFSET_MAX
    } else {
        mz * 5e-6
    };
    let off = |p: &Place| (p.member_mz.unwrap_or(t.mz[p.row]) - mz).abs();
    places(t, mz, tol, Some(rt), &t0_files(inp.minutes))
        .into_iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// Largest area of a row over some files, the cells that hold a flat signal (`Aligned::flat_cell`) left out (0 where none has a peak).
fn peak_kept(t: &Aligned, row: usize, files: &[usize]) -> f64 {
    let kept = files
        .iter()
        .filter(|&&k| !t.flat_cell(row, k))
        .filter_map(|&k| t.measured(row, k));
    kept.fold(0.0, f64::max)
}

/// Largest area of a row over some files (0 where none has a peak).
fn peak(t: &Aligned, row: usize, files: &[usize]) -> f64 {
    t.largest(row, files.iter().copied())
}

/// Gate 1: the treated samples beat the controls by `ratio`. A row that is already in the t0 and passes anyway is a product that also forms: it stays, noted.
pub(super) fn formed(inp: &TpInputs, parent: usize, b: &mut TpBlock) -> Result<()> {
    let m = inp.minutes;
    let treated: Vec<usize> = (0..m.len()).filter(|&k| m[k] > 0.0).collect();
    let t0: Vec<usize> = (0..m.len()).filter(|&k| m[k] == 0.0).collect();
    let others: Vec<usize> = (0..m.len()).filter(|&k| m[k].is_nan()).collect();
    if treated.is_empty() || t0.len() + others.len() == 0 || m.len() != inp.aligned.n_files {
        return Err(Error::new("error.tpNoControls"));
    }
    for r in 0..inp.aligned.len() {
        if r == parent {
            b.status[r] = ST_PARENT;
            continue;
        }
        let (high, from_t0, from_others) = (
            peak(inp.aligned, r, &treated),
            peak(inp.aligned, r, &t0),
            peak(inp.aligned, r, &others),
        );
        if high <= 0.0 || high < inp.params.ratio * from_t0.max(from_others) {
            b.status[r] = ST_CONTROL;
        } else if from_t0 > 0.0 {
            b.notes[r] |= NOTE_T0_PRESENT;
        }
    }
    Ok(())
}

/// Gate 1 with the roles: the treated files must beat each reference by `ratio`, in order the blank, the t0 and the dark, and the first that wins takes
/// the row out with its note. A row in the t0 that passes stays with `NOTE_T0_PRESENT`. Without a t0 the gate runs on the blank and the dark and every
/// row carries `NOTE_NO_T0`. The infusion is neither a reference nor a treated file.
pub(super) fn formed_by_role(
    inp: &TpInputs,
    roles: &TpRoles,
    parent: usize,
    b: &mut TpBlock,
) -> Result<RoleCounts> {
    let t = inp.aligned;
    let refs = [
        (&roles.blank, NOTE_BLANK),
        (&roles.t0, NOTE_T0),
        (&roles.dark, NOTE_DARK),
    ];
    if roles.treated.is_empty()
        || refs.iter().all(|(f, _)| f.is_empty())
        || roles.minutes.len() != t.n_files
    {
        return Err(Error::new("error.tpNoControls"));
    }
    let mut c = RoleCounts {
        no_t0: roles.t0.is_empty(),
        blank_kinds: roles.blank_kinds.clone(),
        ..RoleCounts::default()
    };
    for r in 0..t.len() {
        if c.no_t0 {
            b.notes[r] |= NOTE_NO_T0;
        }
        if r == parent {
            b.status[r] = ST_PARENT;
            continue;
        }
        let high = peak(t, r, &roles.treated);
        let by = refs.iter().find(|(files, _)| {
            let v = peak(t, r, files);
            v > 0.0 && high < inp.params.ratio * v
        });
        match by {
            Some(&(_, bit)) => {
                b.status[r] = ST_CONTROL;
                b.notes[r] |= bit;
                match bit {
                    NOTE_BLANK => c.by_blank += 1,
                    NOTE_T0 => c.by_t0 += 1,
                    _ => c.by_dark += 1,
                }
                // before the flat-signal cells of gap filling (#9380) the row would have passed this gate: the share of the best rows counts it
                let (kept_high, over) = (peak_kept(t, r, &roles.treated), inp.params.ratio);
                let out = refs.iter().any(|(files, _)| {
                    let v = peak_kept(t, r, files);
                    v > 0.0 && kept_high < over * v
                });
                if kept_high > 0.0 && !out {
                    c.flat_rows.push(r as u32);
                }
            }
            None if high <= 0.0 => b.status[r] = ST_CONTROL,
            None if peak(t, r, &roles.t0) > 0.0 => b.notes[r] |= NOTE_T0_PRESENT,
            None => {}
        }
    }
    let (dark, t0) = (peak(t, parent, &roles.dark), peak(t, parent, &roles.t0));
    c.dark_over_t0 = (dark > 0.0 && t0 > 0.0).then(|| dark / t0);
    Ok(c)
}

/// Treated files, in time order, in which both rows have a peak.
fn common(inp: &TpInputs, a: usize, p: usize) -> Vec<usize> {
    let mut files: Vec<usize> = (0..inp.minutes.len())
        .filter(|&k| inp.minutes[k] > 0.0)
        .collect();
    crate::sortc::by(&mut files, |&x, &y| {
        inp.minutes[x].total_cmp(&inp.minutes[y])
    });
    files.retain(|&k| inp.aligned.measured(a, k).is_some() && inp.aligned.measured(p, k).is_some());
    files
}

/// The ratio of the areas `a / p` in each of those files.
fn ratios(inp: &TpInputs, a: usize, p: usize) -> Vec<f64> {
    common(inp, a, p)
        .into_iter()
        .filter_map(|k| Some(inp.aligned.measured(a, k)? / inp.aligned.measured(p, k)?))
        .collect()
}

/// Whether the ratios do not spread more than `isf_cv` (the coefficient of variation), whatever their number.
fn steady(inp: &TpInputs, r: &[f64]) -> bool {
    let m = r.iter().sum::<f64>() / r.len() as f64;
    (r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / r.len() as f64).sqrt() / m
        <= inp.params.isf_cv
}

/// Whether the ratios are constant: enough of them and a coefficient of variation not above `isf_cv`.
fn constant(inp: &TpInputs, r: &[f64]) -> bool {
    r.len() >= inp.params.isf_points && steady(inp, r)
}

/// Share of the narrower peak by which the apexes of two rows of one chromatographic peak may differ in a file.
const APEX_SHARE: f64 = 0.25;

/// Whether row `a` coelutes with row `p` as an in-source fragment would, with too few files to say so: they share fewer than `isf_points` files but at
/// least two, `a` is seen in every file that has `p`, the ratio of their areas is steady and their apexes agree in each shared file. Two compounds of one
/// pathway rise together and can pass this test (known products of a public mixture series do), so it only writes a note; the row keeps its status.
fn coelutes_like_isf(inp: &TpInputs, a: usize, p: usize) -> bool {
    let (t, files) = (inp.aligned, common(inp, a, p));
    let with_p = (0..inp.minutes.len())
        .filter(|&k| inp.minutes[k] > 0.0 && t.measured(p, k).is_some())
        .count();
    let r = ratios(inp, a, p);
    if r.len() < 2 || r.len() >= inp.params.isf_points || with_p != r.len() || !steady(inp, &r) {
        return false;
    }
    files.into_iter().all(|k| {
        let (ca, cp) = (t.cell(a, k), t.cell(p, k));
        let (apex, wide) = (
            f64::from(t.apex_rt[ca]) - f64::from(t.apex_rt[cp]),
            f64::from(t.width[ca]).min(f64::from(t.width[cp])),
        );
        apex.is_finite() && wide > 0.0 && apex.abs() <= APEX_SHARE * wide
    })
}

/// The m/z is among the fragments of the MS2 of the parent or the MS1 ions of its infusion (true when it has neither: it is not contradicted).
fn in_ms2(inp: &TpInputs, mz: f64) -> bool {
    if inp.fragments.is_none() && inp.infusion.is_none() {
        return true;
    }
    let tol = crate::axis::half(mz, inp.params.ppm);
    [inp.fragments, inp.infusion]
        .into_iter()
        .flatten()
        .any(|f| f.iter().any(|&x| (x - mz).abs() <= tol))
}

/// Gate 2, against the parent: a lighter ion that coelutes with it, whose ratio to it is constant along the series and that is in its MS2, is an
/// in-source fragment. With a ratio that is not constant the ion survives the parent or forms later: it stays, noted when the MS2 of the parent holds it.
/// Then, against the accepted products, the same for the ions that differ from one by a usual neutral loss.
pub(super) fn not_in_source(inp: &TpInputs, parent: usize, b: &mut TpBlock) {
    let t = inp.aligned;
    let near = |a: usize, p: usize| (t.rt[a] - t.rt[p]).abs() <= inp.params.isf_rt;
    let parent_mz = b.parent_ion_mz(t);
    for r in 0..t.len() {
        if b.status[r] != ST_TP || t.mz[r] >= parent_mz - 1.0 || !near(r, parent) {
            continue;
        }
        let rat = ratios(inp, r, parent);
        if constant(inp, &rat) && in_ms2(inp, t.mz[r]) {
            b.status[r] = ST_ISF;
        } else if (inp.fragments.is_some() || inp.infusion.is_some())
            && rat.len() >= inp.params.isf_points
            && in_ms2(inp, t.mz[r])
        {
            b.notes[r] |= NOTE_ISF_COELUTES;
        }
    }
    let mut accepted: Vec<usize> = (0..t.len()).filter(|&r| b.status[r] == ST_TP).collect();
    crate::sortc::by(&mut accepted, |&x, &y| t.mz[x].total_cmp(&t.mz[y]));
    let (mut isf, mut few): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    for &r in &accepted {
        let heavier = |is: &dyn Fn(usize) -> bool| {
            LOSSES.iter().any(|&loss| {
                let want = t.mz[r] + loss;
                let tol = crate::axis::half(want, inp.params.ppm);
                let from = accepted.partition_point(|&p| t.mz[p] < want - tol);
                accepted[from..]
                    .iter()
                    .take_while(|&&p| t.mz[p] <= want + tol)
                    .any(|&p| near(r, p) && is(p))
            })
        };
        if heavier(&|p| constant(inp, &ratios(inp, r, p))) {
            isf.push(r);
        } else if heavier(&|p| coelutes_like_isf(inp, r, p)) {
            few.push(r);
        }
    }
    for r in few {
        b.notes[r] |= NOTE_ISF_COELUTES;
    }
    for r in isf {
        b.status[r] = ST_ISF;
        b.notes[r] |= NOTE_ISF_OF_PRODUCT;
    }
}

/// Gate 3: a rule, a cleavage or an imported hypothesis covers the ion, or its MS2 is related to the parent's. Notes the MS2 of low purity.
pub(super) fn explained(inp: &TpInputs, b: &mut TpBlock) {
    // a rule or a cleavage also confirms a row at another adduct the parent shows (#10103)
    let more = super::score::adducts::under_other_adducts(
        inp.hyps,
        inp.aligned,
        (b.parent_row as usize, inp.parent.0),
        inp.params.isf_rt,
    );
    let all: Vec<_> = inp.hyps.iter().cloned().chain(more).collect();
    let matched = match_hypotheses_for(&all, inp.aligned, inp.params.ppm);
    for (r, &opt_h) in matched.iter().enumerate() {
        if let Some(h) = opt_h {
            let s = all[h].sources;
            b.via[r] |= [
                (SRC_RULE, VIA_RULE),
                (SRC_CLEAVAGE, VIA_CLEAVAGE),
                (SRC_IMPORTED, VIA_IMPORTED),
                (SRC_NETWORK, VIA_NETWORK),
            ]
            .iter()
            .filter(|(src, _)| s & src != 0)
            .fold(0, |v, (_, bit)| v | bit);
        }
        if crate::evid::rowproofs::sign_of(&inp.signs[r], crate::evid::Kind::Network)
            == crate::evid::rowproofs::FOR
        {
            b.via[r] |= VIA_MS2;
        }
        let purity =
            (!inp.aligned.meta.is_empty()).then(|| f64::from(inp.aligned.meta.ms2_purity[r]));
        if purity.is_some_and(|p| (0.0..inp.params.purity_min).contains(&p)) {
            b.notes[r] |= NOTE_CHIMERIC_MS2;
        }
        if b.status[r] == ST_TP && b.via[r] == 0 {
            b.status[r] = ST_UNEXPLAINED;
        }
    }
}
