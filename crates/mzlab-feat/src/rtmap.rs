//! Map of retention time of a series (`rtalign` of mzFinder). The anchors are the groups that every file shows and that
//! nothing else crowds: strong, alone in their m/z window and RT neighbourhood, with the apex of the same peak in all files. The apex of an
//! anchor in a file minus its median apex over the files is the RT shift of that file; the curve of a file is piecewise linear between the
//! medians of consecutive groups of anchors. It only tells where a feature is expected in a file; no signal is moved.

use crate::sortc;
use crate::table::Aligned;

/// Parameters of `build` (defaults of `rtalign` and of `features.MIN_HEIGHT`).
#[derive(Debug, Clone, Copy)]
pub struct RtParams {
    pub min_height: f64,
    pub min_anchors: usize,
    /// An anchor whose apexes differ more than this (minutes) between files is not one peak.
    pub max_spread: f64,
    pub crowd_ppm: f64,
    pub crowd_rt: f64,
}

impl Default for RtParams {
    fn default() -> Self {
        RtParams {
            min_height: 2e5,
            min_anchors: 8,
            max_spread: 0.5,
            crowd_ppm: 5.0,
            crowd_rt: 0.5,
        }
    }
}

/// Shift curves: `shift[k * nodes + j]` = apex RT in file k minus the reference RT, at the reference RT `grid[j]` (minutes).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RtMap {
    pub n_files: usize,
    pub grid: Vec<f64>,
    pub shift: Vec<f64>,
    pub n_anchors: usize,
    /// Residual of the anchors against the curve of each file, minutes.
    pub rms: Vec<f64>,
    /// Anchors each file shows (all zero when the map is empty).
    pub per_file: Vec<usize>,
    /// Files that counted for the presence of an anchor: the others (blanks) show far fewer features than the batch.
    pub n_active: usize,
}

/// `np.interp`: clamped outside the grid.
fn interp(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    mzlab_core::signal::interp(x, xp, fp)
}

/// Median of a mutable slice of finite values (NaN when empty), like `np.nanmedian`.
fn nanmedian_buf(a: &mut [f64]) -> f64 {
    if a.is_empty() {
        return f64::NAN;
    }
    let n = a.len();
    let (lower, mid, _) = a.select_nth_unstable_by(n / 2, f64::total_cmp);
    if n % 2 == 1 {
        *mid
    } else {
        let below = lower
            .iter()
            .copied()
            .max_by(f64::total_cmp)
            .unwrap_or(f64::NAN);
        (below + *mid) / 2.0
    }
}

/// Median of the non-NaN values (NaN when there are none), like `np.nanmedian`.
pub(crate) fn nanmedian(v: impl Iterator<Item = f64>) -> f64 {
    let mut a: Vec<f64> = v.filter(|x| !x.is_nan()).collect();
    nanmedian_buf(&mut a)
}

impl RtMap {
    pub fn ok(&self) -> bool {
        self.n_anchors >= 3 && !self.grid.is_empty()
    }

    /// Shift of file `k` at the reference RT `rt` (0 without a curve).
    pub fn at(&self, k: usize, rt: f64) -> f64 {
        if !self.ok() {
            return 0.0;
        }
        let nodes = self.grid.len();
        interp(rt, &self.grid, &self.shift[k * nodes..(k + 1) * nodes])
    }

    /// Where a peak whose reference RT is `ref_rt` is expected in file `k`.
    pub fn expected(&self, ref_rt: f64, k: usize) -> f64 {
        ref_rt + self.at(k, ref_rt)
    }

    /// Reference RT of a peak seen at `rt` in file `k` (inverse of `expected` by one fixed-point step).
    pub fn reference(&self, rt: f64, k: usize) -> f64 {
        rt - self.at(k, rt - self.at(k, rt))
    }
}

/// True for the rows that have no other row within `ppm` and `rt` minutes (an isomer or a neighbour would make the apex ambiguous).
pub fn isolated(al: &Aligned, ppm: f64, rt: f64) -> Vec<bool> {
    let n = al.len();
    let mut ord: Vec<usize> = (0..n).collect();
    sortc::by(&mut ord, |&a, &b| al.mz[a].total_cmp(&al.mz[b]));
    let mz: Vec<f64> = ord.iter().map(|&i| al.mz[i]).collect();
    let mut out = vec![false; n];
    let tol = ppm * 1e-6;
    let (mut lo, mut hi) = (0usize, 0usize);
    let (mut prev_from, mut prev_to) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (s, &g) in ord.iter().enumerate() {
        let m = mz[s];
        if m.is_nan() {
            continue;
        }
        let (from, to) = if ppm < 0.0 {
            (m + ppm, m - ppm)
        } else {
            (m * (1.0 - tol), m * (1.0 + tol))
        };
        // Reset only when bounds move backwards (negative m/z or tol > 1); otherwise O(N) sliding window.
        if from < prev_from {
            lo = 0;
        }
        if to < prev_to {
            hi = lo;
        }
        prev_from = from;
        prev_to = to;
        while lo < n && mz[lo] < from {
            lo += 1;
        }
        while hi < n && mz[hi] <= to {
            hi += 1;
        }
        let crowded = (lo..hi).any(|j| j != s && (al.rt[ord[j]] - al.rt[g]).abs() <= rt);
        out[g] = !crowded;
    }
    out
}

/// The median height of a row over the files that show it (NaN when none does), reusing `buf`.
fn row_strength(al: &Aligned, r: usize, buf: &mut Vec<f64>) -> f64 {
    let cells = r * al.n_files..(r + 1) * al.n_files;
    buf.clear();
    for (&a, &h) in al.apex_rt[cells.clone()].iter().zip(&al.height[cells]) {
        if !a.is_nan() {
            let v = h as f64;
            if !v.is_nan() {
                buf.push(v);
            }
        }
    }
    nanmedian_buf(buf)
}

/// Files that count for the presence of an anchor: a file that shows under a fifth of the median number of features of the batch is a blank (or a
/// failed run) and cannot hold an anchor, so it is left out of the 75 % and of the all-files test.
pub(crate) fn active_files(al: &Aligned) -> Vec<bool> {
    let nf = al.n_files;
    let mut count = vec![0usize; nf];
    for r in 0..al.len() {
        for (k, a) in al.apex_rt[r * nf..(r + 1) * nf].iter().enumerate() {
            count[k] += usize::from(!a.is_nan());
        }
    }
    let med = nanmedian(count.iter().map(|&c| c as f64));
    count.iter().map(|&c| c as f64 * 5.0 >= med).collect()
}

/// The height an anchor needs when the fixed floor (ten times `min_height`) leaves fewer than 3 anchors: a quarter of the 90th percentile of the row
/// heights of the batch, so a low-intensity instrument still finds its anchors. A batch that already has anchors keeps the fixed floor.
fn relative_floor(strong: &[f64], p: &RtParams) -> f64 {
    let mut v: Vec<f64> = strong.iter().copied().filter(|x| !x.is_nan()).collect();
    if v.is_empty() {
        return 10.0 * p.min_height;
    }
    let idx = (v.len() - 1) * 9 / 10;
    let (_, &mut p90, _) = v.select_nth_unstable_by(idx, f64::total_cmp);
    (10.0 * p.min_height).min(0.25 * p90)
}

/// Median of the non-NaN values yielded by `it`, reusing `buf`.
fn median_in(buf: &mut Vec<f64>, it: impl Iterator<Item = f64>) -> f64 {
    buf.clear();
    buf.extend(it.filter(|x| !x.is_nan()));
    nanmedian_buf(buf)
}

/// Rows that anchor the map: strong, narrow in RT across files, isolated, seen in all files (or in 75 % when too few).
pub(crate) fn anchors(al: &Aligned, p: &RtParams) -> Vec<usize> {
    let active = active_files(al);
    let mut buf = Vec::with_capacity(al.n_files);
    anchors_with(al, p, &active, &mut buf)
}

fn anchors_with(al: &Aligned, p: &RtParams, active: &[bool], buf: &mut Vec<f64>) -> Vec<usize> {
    let strength: Vec<f64> = (0..al.len()).map(|r| row_strength(al, r, buf)).collect();
    let iso = isolated(al, p.crowd_ppm, p.crowd_rt);
    let n_active = active.iter().filter(|&&a| a).count();
    let fixed = anchors_above(
        al,
        p,
        &strength,
        &iso,
        active,
        n_active,
        10.0 * p.min_height,
    );
    if fixed.len() >= 3 {
        return fixed;
    }
    anchors_above(
        al,
        p,
        &strength,
        &iso,
        active,
        n_active,
        relative_floor(&strength, p),
    )
}

/// `anchors` with the rows of median height `floor` and above.
fn anchors_above(
    al: &Aligned,
    p: &RtParams,
    strength: &[f64],
    iso: &[bool],
    active: &[bool],
    n_active: usize,
    floor: f64,
) -> Vec<usize> {
    let nf = al.n_files;
    let base: Vec<usize> = (0..al.len())
        .filter(|&r| {
            let apex = &al.apex_rt[r * nf..(r + 1) * nf];
            let seen = apex.iter().filter(|a| !a.is_nan()).map(|&a| a as f64);
            let (mn, mx) = seen.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                (l.min(v), h.max(v))
            });
            strength[r] >= floor && mx - mn <= p.max_spread && iso[r]
        })
        .collect();
    let seen_in = |r: usize| {
        al.apex_rt[r * nf..(r + 1) * nf]
            .iter()
            .zip(active)
            .filter(|&(a, &on)| on && !a.is_nan())
            .count()
    };
    let pick: Vec<usize> = base
        .iter()
        .copied()
        .filter(|&r| seen_in(r) == n_active)
        .collect();
    if pick.len() >= p.min_anchors {
        return pick;
    }
    let need = 3.max((0.75 * n_active as f64).ceil() as usize);
    base.into_iter().filter(|&r| seen_in(r) >= need).collect()
}

/// Of the anchors of `al`, how many are still spread over more than `gap` minutes between files once corrected by `map`, and how many anchors there are.
pub(crate) fn split_anchors(al: &Aligned, map: &RtMap, p: &RtParams, gap: f64) -> (usize, usize) {
    let pick = anchors(al, p);
    let split = pick.iter().filter(|&&r| {
        let apex = &al.apex_rt[r * al.n_files..(r + 1) * al.n_files];
        let seen = apex.iter().enumerate().filter(|(_, a)| !a.is_nan());
        let (lo, hi) = seen.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (k, &a)| {
            let t = map.reference(f64::from(a), k);
            (l.min(t), h.max(t))
        });
        hi - lo > gap
    });
    (split.count(), pick.len())
}

/// Indices of the first row of each group of anchors of the curve (`np.unique(r_[arange(0, m, size), m])` with a short last group merged).
fn node_edges(m: usize) -> Vec<usize> {
    let size = 5.max(m / 12);
    let mut e: Vec<usize> = (0..m).step_by(size).collect();
    e.push(m);
    e.dedup();
    if e.len() > 2 && e[e.len() - 1] - e[e.len() - 2] < size / 2 {
        e.remove(e.len() - 2);
    }
    e
}

/// The map without curves `empty` with the count of the anchors that were found, in all and per file: the note of a correction that is off says them.
pub(crate) fn off_with(al: &Aligned, pick: &[usize], empty: RtMap) -> RtMap {
    RtMap {
        n_anchors: pick.len(),
        per_file: per_file(al, pick),
        ..empty
    }
}

/// Builds the shift curves of the files of `al`. Without enough anchors the map is empty (`ok()` false, all shifts 0).
pub fn build(al: &Aligned, p: &RtParams) -> RtMap {
    let nf = al.n_files;
    let active = active_files(al);
    let n_active = active.iter().filter(|&&a| a).count();
    let empty = RtMap {
        n_files: nf,
        // one value per file of the series
        rms: vec![0.0; nf],
        per_file: vec![0; nf],
        n_active,
        ..RtMap::default()
    };
    if al.is_empty() || nf < 2 {
        return empty;
    }
    let mut buf = Vec::with_capacity(nf);
    let pick = anchors_with(al, p, &active, &mut buf);
    if pick.len() < 3 {
        return off_with(al, &pick, empty);
    }
    let apex = |r: usize, k: usize| al.apex_rt[r * nf + k] as f64;
    let mut rows: Vec<(f64, usize)> = pick
        .iter()
        .map(|&r| (median_in(&mut buf, (0..nf).map(|k| apex(r, k))), r))
        .collect();
    sortc::by(&mut rows, |a, b| a.0.total_cmp(&b.0));
    let m = rows.len();
    let d = |i: usize, k: usize| apex(rows[i].1, k) - rows[i].0;
    let edges = node_edges(m);
    let nodes = edges.len() - 1;
    let mut grid: Vec<f64> = (0..nodes)
        .map(|j| median_in(&mut buf, (edges[j]..edges[j + 1]).map(|i| rows[i].0)))
        .collect();
    let mut cols: Vec<Vec<f64>> = (0..nf)
        .map(|k| {
            (0..nodes)
                .map(|j| {
                    let v = median_in(&mut buf, (edges[j]..edges[j + 1]).map(|i| d(i, k)));
                    if v.is_nan() {
                        0.0
                    } else {
                        v
                    }
                })
                .collect()
        })
        .collect();
    if rows[0].0 < grid[0] {
        grid.insert(0, rows[0].0);
        cols.iter_mut().for_each(|c| c.insert(0, c[0]));
    }
    if rows[m - 1].0 > grid[grid.len() - 1] {
        grid.push(rows[m - 1].0);
        cols.iter_mut().for_each(|c| c.push(c[c.len() - 1]));
    }
    let rms = (0..nf)
        .map(|k| residual(&rows, &grid, &cols[k], |i| d(i, k)))
        .collect();
    RtMap {
        n_files: nf,
        shift: cols.concat(),
        grid,
        n_anchors: m,
        rms,
        per_file: per_file(al, &pick),
        n_active,
    }
}

/// Anchors each file shows.
pub(crate) fn per_file(al: &Aligned, pick: &[usize]) -> Vec<usize> {
    let nf = al.n_files;
    (0..nf)
        .map(|k| {
            pick.iter()
                .filter(|&&r| !al.apex_rt[r * nf + k].is_nan())
                .count()
        })
        .collect()
}

impl RtMap {
    /// Off although it has the anchors it needs: they all have the same RT, so no curve goes through them.
    pub fn flat(&self) -> bool {
        !self.ok() && self.n_anchors >= 3
    }

    /// The line the evidence gets: how many anchors the map has and, when it is off, why (too few anchors for the files that count, or all at one RT).
    pub fn evidence(&self) -> (String, String) {
        let seen = self
            .per_file
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        if self.ok() {
            (
                "applied".into(),
                format!("{} anchors; per file {seen}", self.n_anchors),
            )
        } else {
            let why = if self.flat() {
                "all at one RT"
            } else {
                "3 needed"
            };
            (
                "off".into(),
                format!(
                    "{} anchors ({why}) over {} of {} files; per file {seen}",
                    self.n_anchors, self.n_active, self.n_files
                ),
            )
        }
    }
}

/// Root mean square of the anchors of a file against its curve (0 without anchors in that file).
pub(crate) fn residual(
    rows: &[(f64, usize)],
    grid: &[f64],
    curve: &[f64],
    d: impl Fn(usize) -> f64,
) -> f64 {
    let (mut s, mut n) = (0.0, 0usize);
    for (i, r) in rows.iter().enumerate() {
        let v = d(i);
        if !v.is_nan() {
            let e = v - interp(r.0, grid, curve);
            s += e * e;
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        (s / n as f64).sqrt()
    }
}
