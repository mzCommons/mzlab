//! `raw ms2 parent` (`rawms2`, `docs/agenti/raw-ms2.md`): the ions of a parent (its fragments) looked for in every product-ion scan of the run. A parent ion is
//! *kept* when the scan has a peak at its m/z and *shifted* when it has one at its m/z plus the difference of the two precursors (the same neutral loss).
//! A scan with three ions or more whose chance of that many hits is under `alpha` is found; found scans of one ion (precursor +-5 ppm, time +-0.3 min) make
//! a group. The same pass counts the groups the same rule finds when every ion is moved by 15 offsets that mean nothing (`control`): what the run gives by chance.
//! Evidence, not an identification: a DDA run fragments only the ions it chose, so a missing scan proves nothing. Rules and measure: `docs/agenti/raw-ms2.md`.

use crate::elements::{adducts, C13_STEP};
use crate::error::Result;
use crate::json::{round, Out};
use crate::rawms2::{bad, high_resolution, members_head, tol_used, Ask, Groups, LEVEL};
use crate::rawscan::ScanOut;
use crate::routes::{Query, Routes};

/// Fewest distinct parent ions in one scan, a peak's least share of its scan's base peak (%), and the chance a found scan may have by luck.
pub const MIN_IONS: usize = 3;
pub const MIN_REL: f64 = 2.0;
pub const ALPHA: f64 = 1e-6;
/// Half-width (Da) of the neighbourhood whose peaks give the chance of a hit, and the window of a hit: 1 mDa plus 5 ppm.
const DENSITY: f64 = 10.0;
const WIN_DA: f64 = 1e-3;
const WIN_PPM: f64 = 5e-6;
/// Two precursors in one group: within 5 ppm and 0.3 min of the group's first scan; an ion nearer than 1.5 Da to the parent's precursor has no shifted copy.
const GROUP_PPM: f64 = 5e-6;
const GROUP_MIN: f64 = 0.3;
const MIN_DELTA: f64 = 1.5;
/// The offsets of the control (Da): five that change the mass defect and ten whole-dalton ones. Fixed: no tuning on a run.
pub const CONTROL: [f64; 15] = [
    0.0123, 0.0377, 0.0611, -0.0291, -0.0523, 3.0, 5.0, 7.0, 9.0, 11.0, -3.0, -5.0, -7.0, -9.0,
    -11.0,
];
/// Losses that say nothing about a parent (H2O, NH3, CO2) never count as an ion, and the adducts of the parent are not a product.
/// Rows the route returns when `limit` is not given.
pub const LIMIT: usize = 50;

/// The question: the parent's precursor m/z and its ions (m/z, at least [`MIN_IONS`]), `alpha` and the rows kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Parent {
    pub mz: f64,
    pub ions: Vec<f64>,
    pub alpha: f64,
    pub min_rel: f64,
    pub limit: usize,
    /// `(precursor, rt)` of the MS2 scans of a reference run: a scan that has one is not searched (it is not new). Set by the CLI from `--reference`, and by the
    /// route from `seen=` (the list `op=seen` gives for the reference run).
    pub seen: Vec<(f64, f64)>,
}

impl Parent {
    /// `parent=MZ&ions=A,B,C[&alpha=1e-6][&min_rel=2][&limit=50]`.
    pub fn of(q: &Query) -> Result<Parent> {
        let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>> {
            q.some(k).map_or(Ok(None), |v| {
                v.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x >= lo && *x <= hi)
                    .map(Some)
                    .ok_or_else(|| bad(k, v))
            })
        };
        let mz = num("parent", 1.0, 1e5)?.ok_or_else(|| bad("parent", ""))?;
        let text = q.some("ions").ok_or_else(|| bad("ions", ""))?;
        let mut ions = Vec::new();
        for t in text.split(',') {
            let x = t
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x > 0.0 && *x < mz)
                .ok_or_else(|| bad("ions", text))?;
            ions.push(x);
        }
        crate::sortc::slice_by(&mut ions, |a, b| a.total_cmp(b));
        ions.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        if ions.len() < MIN_IONS || ions.len() > 60 {
            return Err(bad("ions", text));
        }
        let limit = match q.some("limit") {
            None => LIMIT,
            Some(v) => v.trim().parse::<usize>().map_err(|_| bad("limit", v))?,
        };
        Ok(Parent {
            mz,
            ions,
            alpha: num("alpha", 1e-12, 1.0)?.unwrap_or(ALPHA),
            min_rel: num("min_rel", 0.0, 100.0)?.unwrap_or(MIN_REL),
            limit,
            seen: q
                .some("seen")
                .map_or(Ok(Vec::new()), crate::rawms2_seen::parse_seen)?,
        })
    }
}

/// What the operations that have their own question ask: `find`, `checks`, `parent`, `union`.
pub(crate) type Own = (
    Option<crate::rawms2_find::Find>,
    Option<crate::rawms2_checks::Checks>,
    Option<Parent>,
    Option<crate::rawms2_union::Union>,
);

/// The question of the operations that have their own: `find`, `checks`, `parent`.
pub(crate) fn own_questions(op: crate::rawms2::Op, q: &Query) -> Result<Own> {
    use crate::rawms2::Op;
    Ok((
        (op == Op::Find)
            .then(|| crate::rawms2_find::Find::of(q))
            .transpose()?,
        (op == Op::Checks)
            .then(|| crate::rawms2_checks::Checks::of(q))
            .transpose()?,
        (op == Op::Parent).then(|| Parent::of(q)).transpose()?,
        (op == Op::Union)
            .then(|| crate::rawms2_union::Union::of(q))
            .transpose()?,
    ))
}

fn win(x: f64) -> f64 {
    WIN_DA + WIN_PPM * x
}

/// Whether `peaks` (sorted by m/z) has one within the window of `t`.
fn has(peaks: &[(f64, f64)], t: f64) -> Option<(f64, f64)> {
    let i = peaks.partition_point(|p| p.0 < t);
    let near = |k: usize| peaks.get(k).copied().filter(|p| (p.0 - t).abs() <= win(t));
    match (i.checked_sub(1).and_then(near), near(i)) {
        (Some(a), Some(b)) => Some(if (a.0 - t).abs() <= (b.0 - t).abs() {
            a
        } else {
            b
        }),
        (a, b) => a.or(b),
    }
}

/// P(at least `n` hits) when hit `i` has chance `q[i]`, exactly.
fn tail(q: &[f64], n: usize) -> f64 {
    let mut dp = vec![0.0f64; q.len() + 1];
    dp[0] = 1.0;
    for &x in q {
        for k in (1..dp.len()).rev() {
            dp[k] = dp[k] * (1.0 - x) + dp[k - 1] * x;
        }
        dp[0] *= 1.0 - x;
    }
    dp[n.min(q.len() + 1)..].iter().sum::<f64>().clamp(0.0, 1.0)
}

/// What one scan says for one arm (the real ions or the moved ones).
pub(crate) struct Verdict {
    kept: Vec<(f64, f64, f64)>,
    shifted: Vec<(f64, f64, f64)>,
    both: usize,
    pub(crate) p: f64,
}

/// The peaks of a scan that count (`min_rel` % of its base peak, sorted by m/z) against the parent's ions moved by `off`.
fn verdict(ions: &[f64], off: f64, delta: f64, peaks: &[(f64, f64)], base: f64) -> Option<Verdict> {
    if delta.abs() < MIN_DELTA {
        return None;
    }
    let (mut kept, mut shifted, mut both) = (Vec::new(), Vec::new(), 0);
    let mut q = Vec::with_capacity(2 * ions.len());
    for &i in ions {
        let (a, b) = (i + off, i + off + delta);
        let (pa, pb) = (has(peaks, a), has(peaks, b));
        for t in [a, b] {
            let n = peaks.iter().filter(|p| (p.0 - t).abs() <= DENSITY).count() as f64;
            q.push(1.0 - libm::exp(-(n * win(t) / DENSITY)));
        }
        match (pa, pb) {
            (Some(_), Some(_)) => both += 1,
            (Some(p), None) => kept.push((a, p.0, 100.0 * p.1 / base)),
            (None, Some(p)) => shifted.push((a, p.0, 100.0 * p.1 / base)),
            _ => {}
        }
    }
    (kept.len() + shifted.len() >= MIN_IONS).then(|| {
        let p = tail(&q, kept.len() + shifted.len());
        Verdict {
            kept,
            shifted,
            both,
            p,
        }
    })
}

/// A scan the search read: where it is, and the verdict of each arm (index 0 the real ions, then [`CONTROL`]).
pub(crate) struct Seen {
    pub(crate) sid: i64,
    pub(crate) rt: f64,
    pub(crate) prec: f64,
    pub(crate) ce: Option<f64>,
    pub(crate) arms: Vec<Option<Verdict>>,
    pub(crate) group: usize,
}

/// The group of each scan: sorted by precursor then time, a scan joins the last group (a precursor within 5 ppm of its first scan) whose time is within 0.3 min of it.
pub(crate) fn grouped(keys: &[(f64, f64)]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    crate::sortc::slice_by(&mut order, |&a, &b| {
        keys[a]
            .0
            .total_cmp(&keys[b].0)
            .then(keys[a].1.total_cmp(&keys[b].1))
    });
    let (mut seeds, mut gid): (Vec<(f64, f64)>, Vec<usize>) = (Vec::new(), vec![0; keys.len()]);
    for i in order {
        let (p, r) = keys[i];
        let mut hit = None;
        for (k, &(sp, sr)) in seeds.iter().enumerate().rev() {
            if p - sp > GROUP_PPM * sp {
                break;
            }
            if (r - sr).abs() <= GROUP_MIN {
                hit = Some(k);
                break;
            }
        }
        gid[i] = hit.unwrap_or_else(|| {
            seeds.push((p, r));
            seeds.len() - 1
        });
    }
    (gid, seeds.len())
}

/// Whether a precursor is the parent, its isotope, or one of its sodium, ammonium or potassium adducts (5 ppm).
fn is_parent(prec: f64, mz: f64) -> bool {
    let a = adducts();
    let mut steps = vec![0.0, C13_STEP, 2.0 * C13_STEP];
    steps.extend(a[1..4].iter().map(|x| x.1 - a[0].1));
    steps
        .iter()
        .any(|d| (prec - (mz + d)).abs() <= GROUP_PPM * mz)
}

impl<R: crate::idxread::ReadAt> Routes<R> {
    /// `(precursor, rt)` of every product-ion scan of the sample: what a reference run gives to `Parent::seen`.
    pub fn ms2_seen(&mut self) -> Result<Vec<(f64, f64)>> {
        let Some(si) = self.idx.section_of(LEVEL, self.pol) else {
            return Ok(Vec::new());
        };
        let (ar, scans) = self.idx.arrays_scans(si)?;
        Ok(ar
            .rt
            .iter()
            .enumerate()
            .filter_map(|(j, &t)| {
                let p = scans.get(ar.scan_ids[j] as usize)?.ion(f64::NAN);
                p.is_finite().then_some((p, t))
            })
            .collect())
    }

    /// `op=parent`: the product-ion scans of the sample (inside `rt`) that hold the ions of the parent, in groups, with the control.
    pub(crate) fn ms2_parent(&mut self, ask: &Ask) -> Result<ScanOut> {
        let pd = ask.parent.as_ref().ok_or_else(|| bad("parent", ""))?;
        let si = self.idx.section_of(LEVEL, self.pol);
        let mut g = Groups {
            si,
            n_level: 0,
            n_no_precursor: 0,
            tol: tol_used(ask, None),
            v: Vec::new(),
        };
        let (mut seen, mut skipped) = (Vec::new(), [0usize; 3]);
        if let Some(si) = si {
            (seen, skipped) = self.parent_scans(si, ask, pd, &mut g)?;
        }
        Ok(answer(ask, pd, &g, &seen, skipped))
    }

    /// The scans of section `si` that are searched, each with the verdict of the real ions and of the 15 moved sets, and how many were left out
    /// (no precursor or a DIA window, the parent, a scan of the reference run).
    fn parent_scans(
        &mut self,
        si: usize,
        ask: &Ask,
        pd: &Parent,
        g: &mut Groups,
    ) -> Result<(Vec<Seen>, [usize; 3])> {
        let (ar, scans) = self.idx.arrays_scans(si)?;
        g.n_level = ar.rt.len();
        let an = ar
            .scan_ids
            .iter()
            .filter_map(|&k| scans.get(k as usize)?.an.clone())
            .find(|a| !a.is_empty() && a != "?");
        if !high_resolution(an.as_deref()) {
            return Err(bad("parent", "high resolution only"));
        }
        g.tol = tol_used(ask, an);
        let mut skipped = [0usize; 3];
        let mut lut = vec![u32::MAX; ar.rt.len()];
        let (mut pos, mut meta) = (Vec::<usize>::new(), Vec::<(f64, f64)>::new());
        for (j, &t) in ar.rt.iter().enumerate() {
            let s = scans.get(ar.scan_ids[j] as usize);
            let p = s.map_or(f64::NAN, |s| s.ion(f64::NAN));
            g.n_no_precursor += usize::from(!p.is_finite());
            if !ask.rt.is_none_or(|(a, b)| t >= a && t <= b) {
                continue;
            }
            let wide = s.is_some_and(|s| s.wide_window().is_some());
            let known = |&(sp, sr): &(f64, f64)| {
                (p - sp).abs() <= GROUP_PPM * sp && (t - sr).abs() <= GROUP_MIN
            };
            if !p.is_finite() || wide {
                skipped[0] += 1;
            } else if is_parent(p, pd.mz) {
                skipped[1] += 1;
            } else if pd.seen.iter().any(known) {
                skipped[2] += 1;
            } else {
                lut[j] = pos.len() as u32;
                pos.push(j);
                meta.push((p, t));
            }
        }
        let (lo, hi) = (pd.ions[0] - 25.0, pd.ions[pd.ions.len() - 1] + 25.0);
        let mut base = vec![0.0f64; pos.len()];
        let mut kept: Vec<Vec<(f64, f64)>> = vec![Vec::new(); pos.len()];
        if !pos.is_empty() {
            self.idx.each_peak_for(si, &lut, |c, mz, y| {
                base[c] = base[c].max(y);
                let d = meta[c].0 - pd.mz;
                if (mz >= lo && mz <= hi) || (mz >= lo + d && mz <= hi + d) {
                    kept[c].push((mz, y));
                }
            })?;
        }
        let (ar, scans) = self.idx.arrays_scans(si)?;
        let (gid, _) = grouped(&meta);
        let mut seen = Vec::with_capacity(pos.len());
        for (c, &j) in pos.iter().enumerate() {
            let pk = counted(&kept[c], base[c], pd.min_rel);
            let delta = meta[c].0 - pd.mz;
            let mut arms = vec![verdict(&pd.ions, 0.0, delta, &pk, base[c])];
            arms.extend(
                CONTROL
                    .iter()
                    .map(|&o| verdict(&pd.ions, o, delta, &pk, base[c])),
            );
            seen.push(Seen {
                sid: ar.scan_ids[j],
                rt: meta[c].1,
                prec: meta[c].0,
                ce: scans
                    .get(ar.scan_ids[j] as usize)
                    .and_then(crate::rawms2::ce_of),
                arms,
                group: gid[c],
            });
        }
        Ok((seen, skipped))
    }
}

/// The peaks of a scan that count (`min_rel` % of its base peak), sorted by m/z.
fn counted(peaks: &[(f64, f64)], base: f64, min_rel: f64) -> Vec<(f64, f64)> {
    let mut pk: Vec<(f64, f64)> = peaks
        .iter()
        .copied()
        .filter(|p| base > 0.0 && p.1 >= min_rel / 100.0 * base)
        .collect();
    crate::sortc::slice_by(&mut pk, |a, b| a.0.total_cmp(&b.0));
    pk
}

/// The groups that have a scan of arm `a` with a chance of at most `alpha`, in order.
pub(crate) fn found_groups(seen: &[Seen], a: usize, alpha: f64) -> Vec<usize> {
    let mut v: Vec<usize> = seen
        .iter()
        .filter(|s| s.arms[a].as_ref().is_some_and(|x| x.p <= alpha))
        .map(|s| s.group)
        .collect();
    crate::sortc::slice_by(&mut v, |a, b| a.cmp(b));
    v.dedup();
    v
}

/// The found groups as `(chance, group, best scan)`, the surest first.
fn best_scans(seen: &[Seen], found: &[usize], alpha: f64) -> Vec<(f64, usize, usize)> {
    let chance = |i: usize| seen[i].arms[0].as_ref().map_or(1.0, |x| x.p);
    let mut rows: Vec<(f64, usize, usize)> = found
        .iter()
        .map(|&gr| {
            let best = (0..seen.len())
                .filter(|&i| seen[i].group == gr && chance(i) <= alpha)
                .min_by(|&a, &b| {
                    chance(a)
                        .total_cmp(&chance(b))
                        .then(seen[a].rt.total_cmp(&seen[b].rt))
                })
                .unwrap_or(0);
            (chance(best), gr, best)
        })
        .collect();
    crate::sortc::slice_by(&mut rows, |a, b| {
        a.0.total_cmp(&b.0)
            .then(seen[a.2].rt.total_cmp(&seen[b.2].rt))
    });
    rows
}

/// The members, summary and rows of the answer.
fn answer(ask: &Ask, pd: &Parent, g: &Groups, seen: &[Seen], skipped: [usize; 3]) -> ScanOut {
    let n_groups = seen.iter().map(|s| s.group + 1).max().unwrap_or(0);
    let found = found_groups(seen, 0, pd.alpha);
    let control: Vec<usize> = (1..=CONTROL.len())
        .map(|a| found_groups(seen, a, pd.alpha).len())
        .collect();
    let rows = best_scans(seen, &found, pd.alpha);
    let keep = if pd.limit == 0 {
        rows.len()
    } else {
        pd.limit.min(rows.len())
    };
    let out_rows: Vec<String> = rows[..keep]
        .iter()
        .map(|&(_, gr, b)| row(seen, (gr, b), pd))
        .collect();
    let mean = control.iter().sum::<usize>() as f64 / control.len() as f64;
    let mut m = Out::default();
    m.raw(&members_head(ask, g));
    m.raw(",\"parent\":").num(pd.mz);
    m.raw(",\"ions\":").floats(&pd.ions);
    m.raw(",\"min_ions\":").int(MIN_IONS as i64);
    m.raw(",\"min_rel\":").num(pd.min_rel);
    m.raw(",\"alpha\":").num(pd.alpha);
    m.raw(",\"control\":{\"offsets\":").floats(&CONTROL);
    m.raw(",\"groups_found\":[");
    for (i, c) in control.iter().enumerate() {
        m.raw(if i > 0 { "," } else { "" }).int(*c as i64);
    }
    m.raw("],\"groups\":[");
    for a in 1..=CONTROL.len() {
        m.raw(if a > 1 { "," } else { "" })
            .raw(&crate::rawms2_union::arm_keys(seen, a, pd.alpha));
    }
    m.raw("],\"mean\":").num(round(mean, 2));
    m.raw(",\"max\":")
        .int(control.iter().copied().max().unwrap_or(0) as i64)
        .raw("}");
    let mut s = Out::default();
    s.raw("{\"n_scans\":").int(g.n_level as i64);
    s.raw(",\"n_searched\":").int(seen.len() as i64);
    s.raw(",\"n_skipped_precursor\":").int(skipped[0] as i64);
    s.raw(",\"n_skipped_parent\":").int(skipped[1] as i64);
    s.raw(",\"n_skipped_reference\":").int(skipped[2] as i64);
    s.raw(",\"n_groups_searched\":").int(n_groups as i64);
    s.raw(",\"n_groups_found\":").int(rows.len() as i64);
    s.raw(",\"n_shown\":").int(keep as i64);
    s.raw(",\"limit\":").int(pd.limit as i64).raw("}");
    ScanOut {
        members: m.0,
        summary: s.0,
        n_bins: out_rows.len(),
        rows: out_rows,
    }
}

/// One group: its best scan (the lowest chance), the ions it holds and how many scans of the group were found.
fn row(seen: &[Seen], (gr, b): (usize, usize), pd: &Parent) -> String {
    let (s, pmz) = (&seen[b], pd.mz);
    let v = s.arms[0].as_ref();
    let n_found = seen
        .iter()
        .filter(|x| x.group == gr && x.arms[0].as_ref().is_some_and(|y| y.p <= pd.alpha))
        .count();
    let n_scans = seen.iter().filter(|x| x.group == gr).count();
    let mut o = Out::default();
    o.raw("{\"scan\":")
        .int(s.sid)
        .raw(",\"rt\":")
        .num(round(s.rt, 4));
    o.raw(",\"precursor_mz\":").num(round(s.prec, 4));
    o.raw(",\"delta\":").num(round(s.prec - pmz, 4));
    o.raw(",\"ce\":").opt(s.ce.map(|c| round(c, 2)));
    o.raw(",\"n_scans\":").int(n_scans as i64);
    o.raw(",\"n_found\":").int(n_found as i64);
    if let Some(v) = v {
        o.raw(",\"n_kept\":").int(v.kept.len() as i64);
        o.raw(",\"n_shifted\":").int(v.shifted.len() as i64);
        o.raw(",\"n_both\":").int(v.both as i64);
        o.raw(",\"log10_p\":")
            .num(round(libm::log10(v.p.max(1e-300)), 2));
        o.raw(",\"ions\":[");
        let mut first = true;
        for (kind, list) in [("kept", &v.kept), ("shifted", &v.shifted)] {
            for &(ion, mz, rel) in list {
                o.raw(if first { "" } else { "," });
                first = false;
                let want = if kind == "kept" {
                    ion
                } else {
                    ion + (s.prec - pmz)
                };
                o.raw("{\"ion\":").num(round(ion, 5));
                o.raw(",\"kind\":").str(kind);
                o.raw(",\"mz\":").num(round(mz, 5));
                o.raw(",\"error_ppm\":")
                    .num(round((mz - want) / want * 1e6, 2));
                o.raw(",\"rel\":").num(round(rel, 2)).raw("}");
            }
        }
        o.raw("]");
    }
    o.raw("}");
    o.0
}

#[cfg(test)]
#[path = "rawms2_parent_tests.rs"]
mod tests;
