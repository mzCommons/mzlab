//! Pseudo MS2 spectra from a DIA run (SWATH, MSE): for every precursor, the fragments whose ion trace follows the trace of the precursor.
//! Pure functions on slices (no files, no threads, sums in a fixed order); used by `spectra.ms2` of the CLI with `dia_pseudo`. `docs/agenti/dia.md`.
use crate::sortc::SortC;
use std::ops::Range;

/// One scan of the run. `iso` is the isolation window `(low, high)` of an MS2; `None` on an MS2 means all ions (MSE). Peaks sorted by m/z.
#[derive(Clone, Copy)]
pub struct DiaScan<'a> {
    pub rt_s: f64,
    pub level: u8,
    /// 1, -1, or 0 when the scan does not say: a window and the MS1 trace are read in one polarity.
    pub pol: i8,
    pub iso: Option<(f64, f64)>,
    /// The collision energy, when the scan says it: `energies` reads the turns of a window that changes it.
    pub ce: Option<f64>,
    pub mz: &'a [f64],
    pub int: &'a [f64],
}

/// A precursor and the RT range (seconds) where the traces are compared: its peak and some baseline around it. The peak alone has too few cycles: chance
/// fragments then follow it as well as the true ones.
pub struct Prec {
    pub id: String,
    pub mz: f64,
    /// The highest charge it can have, without sign; 0 when nothing says it: no fragment is then too heavy.
    pub max_charge: u32,
    pub rt_lo_s: f64,
    pub rt_hi_s: f64,
    /// The edges (seconds) of the peak inside that range, when they are known.
    pub peak_s: Option<(f64, f64)>,
}

pub struct DiaParams {
    /// Least Pearson correlation between the trace of a fragment and that of the precursor.
    pub min_corr: f64,
    /// Fewest cycles of the RT range.
    pub min_points: usize,
    /// Largest distance between the apexes, in cycles.
    pub max_shift: usize,
    pub frag_ppm: f64,
    /// Candidate fragments: peaks of the scan at the apex above this fraction of its base peak.
    pub min_rel: f64,
}

impl Default for DiaParams {
    fn default() -> Self {
        DiaParams {
            min_corr: 0.9,
            min_points: 5,
            max_shift: 1,
            frag_ppm: 10.0,
            min_rel: 0.01,
        }
    }
}

/// How far above `charge x m/z` a peak may lie, Da: the isotopes of the precursor (M+4 with two chlorine atoms or one bromine and one chlorine atom).
const ISOTOPES_DA: f64 = 4.5;

impl Prec {
    /// The highest m/z a fragment can have: all the mass of the precursor on one charge. A heavier ion only elutes at the same time.
    fn max_fragment(&self) -> f64 {
        match self.max_charge {
            0 => f64::INFINITY,
            z => self.mz * f64::from(z) + ISOTOPES_DA,
        }
    }
}

/// The pseudo spectrum of a precursor: `peaks` are `(m/z, intensity at the apex, correlation)` in m/z order.
#[derive(Debug, Clone, PartialEq)]
pub struct Pseudo {
    pub id: String,
    pub apex_rt_s: f64,
    pub peaks: Vec<(f64, f64, f64)>,
}

/// Highest intensity of the scan within `ppm` of `mz` (0 when none).
fn max_near(s: &DiaScan, mz: f64, ppm: f64) -> f64 {
    max_between(s, mz, (ppm, ppm))
}

/// Highest intensity of the scan from `below` ppm under `mz` to `above` ppm over it (0 when none).
fn max_between(s: &DiaScan, mz: f64, (below, above): (f64, f64)) -> f64 {
    let (lo, hi) = (mz - mz * below * 1e-6, mz + mz * above * 1e-6);
    let from = s.mz.partition_point(|m| *m < lo);
    let mut best = 0.0f64;
    for k in from..s.mz.len() {
        if s.mz[k] > hi {
            break;
        }
        best = best.max(s.int[k]);
    }
    best
}

/// Leaves one peak for each fragment. A file can list the detector bins beside a peak as peaks of their own: their trace and height are read from the
/// highest one, so each repeats that fragment. `own` is the height of each peak in the scan. A peak with a higher one within `ppm` goes (the first stays
/// on a tie). To do after the correlation: the highest bin can fail where the one beside it passes.
fn drop_repeats(peaks: &[(f64, f64, f64)], own: &[f64], ppm: f64) -> Vec<(f64, f64, f64)> {
    let is_top = |k: &usize| {
        let (k, mz) = (*k, peaks[*k].0);
        let tol = mz * ppm * 1e-6;
        let mut before = (0..k).rev().take_while(|&j| peaks[j].0 >= mz - tol);
        let mut after = (k + 1..peaks.len()).take_while(|&j| peaks[j].0 <= mz + tol);
        before.all(|j| own[j] < own[k]) && after.all(|j| own[j] <= own[k])
    };
    (0..peaks.len()).filter(is_top).map(|k| peaks[k]).collect()
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (dx, dy) = (x - ma, y - mb);
        sab += dx * dy;
        saa += dx * dx;
        sbb += dy * dy;
    }
    if saa <= 0.0 || sbb <= 0.0 {
        return 0.0;
    }
    sab / (saa * sbb).sqrt()
}

/// Index of the first maximum.
fn apex(v: &[f64]) -> usize {
    let mut at = 0;
    for (k, x) in v.iter().enumerate() {
        if *x > v[at] {
            at = k;
        }
    }
    at
}

/// A strong ion that saturates the detector of a time-of-flight instrument is written tens of ppm too heavy at the top of its peak only: the sides then
/// fall out of the window around the m/z of the top. A fragment of at least `STRONG` of the base peak is looked for again `DRIFT` times as far below.
const STRONG: f64 = 0.1;
const DRIFT: f64 = 3.0;

/// The trace of a fragment and its correlation with the precursor `xic`. `strong`: it can have saturated the detector.
fn fragment_trace(
    cycles: &[&DiaScan],
    (xic, top): (&[f64], usize),
    mz: f64,
    strong: bool,
    p: &DiaParams,
) -> (Vec<f64>, f64) {
    let read = |below: f64| {
        let t: Vec<f64> = cycles
            .iter()
            .map(|s| max_between(s, mz, (below, p.frag_ppm)))
            .collect();
        let corr = pearson(&t, xic);
        (t, corr)
    };
    let near = read(p.frag_ppm);
    if near.1 >= p.min_corr || !strong {
        return near;
    }
    let far = read(DRIFT * p.frag_ppm);
    // a higher peak below it at the top is another ion
    match far.0[top] > near.0[top] {
        true => near,
        false => far,
    }
}

/// The isolation window of MS2 scans (none: every ion) and the scans in it.
type Window<'a> = (Option<(f64, f64)>, Vec<&'a DiaScan<'a>>);

/// A frame with more windows than this on one m/z has sliding windows. Fixed windows overlap at most two by two.
const FIXED: usize = 2;

/// The sum of several scans, with the time of the middle one.
struct Cycle {
    rt_s: f64,
    mz: Vec<f64>,
    int: Vec<f64>,
}

impl Cycle {
    fn sum(scans: &[&DiaScan]) -> Cycle {
        let mut all: Vec<(f64, f64)> = Vec::new();
        for s in scans {
            all.extend(s.mz.iter().copied().zip(s.int.iter().copied()));
        }
        all.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut c = Cycle {
            rt_s: scans[scans.len() / 2].rt_s,
            mz: Vec::new(),
            int: Vec::new(),
        };
        for (mz, y) in all {
            match c.int.last_mut() {
                Some(last) if c.mz.last() == Some(&mz) => *last += y,
                _ => {
                    c.mz.push(mz);
                    c.int.push(y);
                }
            }
        }
        c
    }

    fn view(&self) -> DiaScan<'_> {
        DiaScan {
            rt_s: self.rt_s,
            level: 2,
            pol: 0,
            iso: None,
            ce: None,
            mz: &self.mz,
            int: &self.int,
        }
    }
}

/// The most energies a window can take in turn; more are the ramp of a run that sets one for each precursor.
const MAX_ENERGIES: usize = 8;

/// The cycles of `energies` with their polarity and window, and the scans left as they are.
type Turns<'a> = (Vec<(i8, Option<(f64, f64)>, Cycle)>, Vec<DiaScan<'a>>);

/// The turns of the windows scanned at several collision energies one after the other (All Ions at 10, 20 and 40 eV): the scans of one turn are one cycle, with
/// each fragment at the energy that gives it the most. Read as they are, the trace of a fragment would jump at every scan. Returns the cycles of
/// those windows with their polarity and window, and the other scans.
fn energies<'a>(scans: &[DiaScan<'a>]) -> Turns<'a> {
    let (mut turns, mut rest) = (Vec::new(), Vec::new());
    let mut groups: Vec<Vec<&DiaScan<'a>>> = Vec::new();
    // a run of thousands of windows (a frame each) states one energy: nothing to look for
    let mut known: Vec<f64> = Vec::new();
    for ce in scans.iter().filter(|s| s.level == 2).filter_map(|s| s.ce) {
        if !known.contains(&ce) {
            known.push(ce);
        }
        if known.len() > MAX_ENERGIES {
            break;
        }
    }
    if !(2..=MAX_ENERGIES).contains(&known.len()) {
        return (turns, scans.to_vec());
    }
    for s in scans {
        if s.level != 2 || s.ce.is_none() {
            rest.push(*s);
            continue;
        }
        let of = |g: &&mut Vec<&DiaScan>| g[0].iso == s.iso && g[0].pol == s.pol;
        match groups.iter_mut().find(of) {
            Some(g) => g.push(s),
            None => groups.push(vec![s]),
        }
    }
    for mut g in groups {
        g.sortc_by(|a, b| a.rt_s.total_cmp(&b.rt_s));
        let mut cut = vec![0];
        for k in 1..g.len() {
            if g[cut[cut.len() - 1]..k].iter().any(|s| s.ce == g[k].ce) {
                cut.push(k);
            }
        }
        // the energy changes once in the run, or never
        if 2 * g.len() < 3 * cut.len() {
            rest.extend(g.into_iter().copied());
            continue;
        }
        cut.push(g.len());
        turns.extend(
            cut.windows(2)
                .map(|w| (g[0].pol, g[0].iso, Cycle::sum(&g[w[0]..w[1]]))),
        );
    }
    (turns, rest)
}

/// The scans of one polarity in time order, sorted once for all the precursors of the run.
struct Lane<'a> {
    ms1: Vec<&'a DiaScan<'a>>,
    /// The MS2 scans of each window, the windows in the order the run shows them.
    windows: Vec<Window<'a>>,
}

impl<'a> Lane<'a> {
    fn new(scans: &'a [DiaScan<'a>], pol: i8) -> Lane<'a> {
        let mut lane = Lane {
            ms1: Vec::new(),
            windows: Vec::new(),
        };
        let mut at = 0;
        for s in scans.iter().filter(|s| s.pol == pol) {
            if s.level == 1 {
                lane.ms1.push(s);
            } else if s.level == 2 {
                // the windows come in the same order in every cycle: look first at the one after the last (a run can have thousands)
                at = if lane.windows.get(at + 1).is_some_and(|w| w.0 == s.iso) {
                    at + 1
                } else {
                    let known = lane.windows.iter().position(|w| w.0 == s.iso);
                    known.unwrap_or_else(|| {
                        lane.windows.push((s.iso, Vec::new()));
                        lane.windows.len() - 1
                    })
                };
                lane.windows[at].1.push(s);
            }
        }
        lane.ms1.sortc_by(|a, b| a.rt_s.total_cmp(&b.rt_s));
        for w in &mut lane.windows {
            w.1.sortc_by(|a, b| a.rt_s.total_cmp(&b.rt_s));
        }
        lane
    }

    /// The MS2 scans of the window that holds `mz`: the one whose centre is the closest (a scan without window holds every ion, last choice).
    fn window_of(&self, mz: f64) -> Option<&[&'a DiaScan<'a>]> {
        let mut best: Option<(f64, usize)> = None;
        for (k, w) in self.windows.iter().enumerate() {
            let dist = match w.0 {
                Some((lo, hi)) if lo <= mz && mz <= hi => ((lo + hi) / 2.0 - mz).abs(),
                Some(_) => continue,
                None => f64::MAX,
            };
            if best.is_none_or(|b| dist < b.0) {
                best = Some((dist, k));
            }
        }
        best.map(|b| self.windows[b.1].1.as_slice())
    }

    /// The cycles of `prec` in a run whose windows slide with the mobility (Synchro-PASEF): one frame has a window for each mobility scan, and many of them hold
    /// the precursor. A cycle is the sum of those windows in all the frames between two MS1 scans: only the frame that isolates the precursor at its own
    /// mobility has its fragments, and the file does not say which one. `None` when no frame has more than `FIXED` windows on it.
    fn sliding(&self, prec: &Prec) -> Option<Vec<Cycle>> {
        let holds = |w: &&Window| w.0.is_some_and(|(lo, hi)| lo <= prec.mz && prec.mz <= hi);
        let mut parts: Vec<&DiaScan> = Vec::new();
        for (_, scans) in self.windows.iter().filter(holds) {
            let from = scans.partition_point(|s| s.rt_s < prec.rt_lo_s);
            let to = scans.partition_point(|s| s.rt_s <= prec.rt_hi_s);
            parts.extend(scans.get(from..to)?);
        }
        parts.sortc_by(|a, b| a.rt_s.total_cmp(&b.rt_s));
        if !parts.windows(FIXED + 1).any(|w| w[0].rt_s == w[FIXED].rt_s) {
            return None;
        }
        let turn = |s: &DiaScan| self.ms1.partition_point(|m| m.rt_s <= s.rt_s);
        let sum = |c: &[&DiaScan]| Cycle::sum(c);
        Some(parts.chunk_by(|a, b| turn(a) == turn(b)).map(sum).collect())
    }

    /// The trace of the precursor in the MS1 scans, interpolated linearly to the times of the cycles (in time order). Only the scans around them are read.
    fn precursor_trace(&self, mz: f64, ppm: f64, times: &[f64]) -> Vec<f64> {
        let (Some(first), Some(last)) = (times.first(), times.last()) else {
            return Vec::new();
        };
        let from = self.ms1.partition_point(|s| s.rt_s < *first);
        let to = self.ms1.partition_point(|s| s.rt_s < *last);
        let near = &self.ms1[from.saturating_sub(1)..(to + 1).min(self.ms1.len())];
        let ms1: Vec<(f64, f64)> = near
            .iter()
            .map(|s| (s.rt_s, max_near(s, mz, ppm)))
            .collect();
        times
            .iter()
            .map(|t| {
                let at = ms1.partition_point(|p| p.0 < *t);
                match (at.checked_sub(1).map(|k| ms1[k]), ms1.get(at)) {
                    (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
                    (Some(a), None) => a.1,
                    (_, Some(b)) => b.1,
                    (None, None) => 0.0,
                }
            })
            .collect()
    }
}

/// The apex of the peak with edges `(lo, hi)` and the cycles to compare. The apex is the highest cycle between the edges, or the maximum the trace climbs to from
/// there: the edges are those of the aligned run, and a file may elute a little off them. On each side, from half a width past the edge, the cycles stop
/// where the trace is again above half the apex: that is another peak of the same m/z. Nearer than that a noisy flank would leave too few cycles.
fn own_peak(times: &[f64], xic: &[f64], (lo, hi): (f64, f64)) -> (usize, Range<usize>) {
    let a = times.partition_point(|t| *t < lo);
    let b = times.partition_point(|t| *t <= hi);
    if a >= b {
        return (apex(xic), 0..xic.len());
    }
    let from = a + apex(&xic[a..b]);
    let mut top = from;
    while top > 0 && xic[top - 1] > xic[top] {
        top -= 1;
    }
    while top + 1 < xic.len() && xic[top + 1] > xic[top] {
        top += 1;
    }
    let (moved, pad) = (times[top] - times[from], (hi - lo) / 2.0);
    let other = |k: &usize| {
        let past = times[*k] < lo + moved - pad || times[*k] > hi + moved + pad;
        past && xic[*k] > xic[top] / 2.0
    };
    let start = (0..top).rev().find(other).map_or(0, |k| k + 1);
    let end = (top..xic.len()).find(other).unwrap_or(xic.len());
    (top, start..end)
}

/// The pseudo spectrum of `prec` in the scans of one polarity, with the height of the precursor at its apex.
fn one(lane: &Lane, prec: &Prec, p: &DiaParams) -> Option<(Pseudo, f64)> {
    let summed = lane.sliding(prec).unwrap_or_default();
    let views: Vec<DiaScan> = summed.iter().map(Cycle::view).collect();
    let refs: Vec<&DiaScan> = views.iter().collect();
    let all = match refs.is_empty() {
        true => lane.window_of(prec.mz)?,
        false => refs.as_slice(),
    };
    let from = all.partition_point(|s| s.rt_s < prec.rt_lo_s);
    let to = all.partition_point(|s| s.rt_s <= prec.rt_hi_s);
    let mut cycles = all.get(from..to)?;
    if cycles.len() < p.min_points.max(2) {
        return None;
    }
    let mut times: Vec<f64> = cycles.iter().map(|s| s.rt_s).collect();
    let mut xic = lane.precursor_trace(prec.mz, p.frag_ppm, &times);
    let mut top = apex(&xic);
    if let Some(edges) = prec.peak_s {
        let (at, own) = own_peak(&times, &xic, edges);
        if own.len() < p.min_points.max(2) {
            return None;
        }
        top = at - own.start;
        cycles = &cycles[own.clone()];
        times = times[own.clone()].to_vec();
        xic = xic[own].to_vec();
    }
    if xic[top] <= 0.0 {
        return None;
    }
    let at = cycles[top];
    let base = at.int.iter().fold(0.0f64, |m, v| m.max(*v));
    let (mut peaks, mut heights) = (Vec::new(), Vec::new());
    let own = at.mz.partition_point(|m| *m <= prec.max_fragment());
    for (k, mz) in at.mz[..own].iter().enumerate() {
        if at.int[k] <= 0.0 || at.int[k] < p.min_rel * base {
            continue;
        }
        let strong = at.int[k] >= STRONG * base;
        let (trace, corr) = fragment_trace(cycles, (&xic, top), *mz, strong, p);
        if corr >= p.min_corr && apex(&trace).abs_diff(top) <= p.max_shift {
            peaks.push((*mz, trace[top], corr));
            heights.push(at.int[k]);
        }
    }
    if peaks.is_empty() {
        return None;
    }
    Some((
        Pseudo {
            id: prec.id.clone(),
            apex_rt_s: times[top],
            peaks: drop_repeats(&peaks, &heights, p.frag_ppm),
        },
        xic[top],
    ))
}

/// The pseudo spectra of the precursors that have one, in the order of `precs`. A precursor with fewer than `min_points` cycles, no trace in the
/// MS1 scans or no correlated fragment has none. Isomers that elute together share their fragments: the traces cannot tell them apart.
/// Windows are grouped per polarity: in a run that switches, a precursor takes the polarity where its MS1 trace is the highest (the first on a tie).
pub fn pseudo_ms2(scans: &[DiaScan], precs: &[Prec], p: &DiaParams) -> Vec<Pseudo> {
    let (turns, mut all) = energies(scans);
    all.extend(turns.iter().map(|(pol, iso, c)| DiaScan {
        pol: *pol,
        iso: *iso,
        ..c.view()
    }));
    let scans = all.as_slice();
    let mut pols: Vec<i8> = Vec::new();
    for s in scans {
        if !pols.contains(&s.pol) {
            pols.push(s.pol);
        }
    }
    pols.sortc_by(|a, b| b.cmp(a));
    let lanes: Vec<Lane> = pols.iter().map(|&pol| Lane::new(scans, pol)).collect();
    precs
        .iter()
        .filter_map(|prec| {
            let mut best: Option<(Pseudo, f64)> = None;
            for lane in &lanes {
                if let Some(x) = one(lane, prec, p)
                    && best.as_ref().is_none_or(|b| x.1 > b.1)
                {
                    best = Some(x);
                }
            }
            best.map(|b| b.0)
        })
        .collect()
}
