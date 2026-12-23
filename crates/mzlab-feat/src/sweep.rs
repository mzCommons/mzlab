//! Walk through the peak table of a section once, handing every feature the peaks in its window of m/z.
//!
//! The ranges are sorted by their lower bound, like the peaks of the table, so a slab of at most `max_peaks` peaks serves the next ranges;
//! it reads only the runs of the table those ranges touch (sparse ranges skip the rest), and the result for a feature does not depend on the slabs.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::trace_base::{filled, reserve};
use std::sync::{Mutex, OnceLock};

/// Peaks of a slab: m/z, intensity and position of the scan (in the section), in table order.
#[derive(Default)]
pub(crate) struct Slab {
    pub(crate) mz: Vec<f64>,
    pub(crate) it: Vec<f64>,
    pub(crate) pos: Vec<u32>,
    by_scan: OnceLock<ByScan>,
    /// Cursors of `add_trace` (the single-thread path); parallel callers keep their own (`add_trace_cur`).
    cur: Mutex<Vec<u32>>,
}

/// The peaks of a slab grouped by scan, each scan in table order: `orig` is the table position, so the peaks of a window `a..b` of a scan are
/// found by bisection instead of by walking the whole window of the table.
struct ByScan {
    start: Vec<u32>,
    orig: Vec<u32>,
    it: Vec<f64>,
}

/// Fewest peaks worth sharing between threads when a slab is grouped by scan.
const SCATTER_MIN: usize = 200_000;

impl ByScan {
    fn new(pos: &[u32], it: &[f64]) -> Result<ByScan> {
        let nscan = pos.iter().max().map_or(0, |&m| m as usize + 1);
        let mut start = filled(nscan + 1, 0u32)?;
        for &s in pos {
            start[s as usize + 1] += 1;
        }
        for k in 0..nscan {
            start[k + 1] += start[k];
        }
        let mut orig = filled(pos.len(), 0u32)?;
        let mut y = filled(pos.len(), 0.0f64)?;
        // the spare cores stay leased while the parts are filled
        let held = (pos.len() >= SCATTER_MIN).then(|| mzlab_core::spare::lease(3));
        let lease = held.as_ref().map_or(0, |l| l.count());
        // blocks of consecutive scans with about the same number of peaks: each fills its own part of the arrays, so no thread writes to
        // another's, and the order inside a scan is the order of `pos` whoever fills it
        let mut cut = vec![0usize];
        for k in 1..=lease {
            let want = (pos.len() * k / (lease + 1)) as u32;
            cut.push(start.partition_point(|&v| v < want).min(nscan));
        }
        cut.push(nscan);
        let (mut o, mut yy) = (&mut orig[..], &mut y[..]);
        let mut parts = Vec::new();
        for w in cut.windows(2) {
            let n = (start[w[1]] - start[w[0]]) as usize;
            let (oa, ob) = std::mem::take(&mut o).split_at_mut(n);
            let (ya, yb) = std::mem::take(&mut yy).split_at_mut(n);
            (o, yy) = (ob, yb);
            parts.push((w[0]..w[1], oa, ya));
        }
        scatter(parts, pos, it, &start);
        Ok(ByScan { start, orig, it: y })
    }
}

type Part<'a> = (std::ops::Range<usize>, &'a mut [u32], &'a mut [f64]);

/// Fills each part: for the scans of the range, `orig` gets the table position and `y` the intensity of their peaks, in order of `pos`.
fn scatter(parts: Vec<Part>, pos: &[u32], it: &[f64], start: &[u32]) {
    let fill = |(scans, orig, y): Part| {
        let base = start[scans.start];
        let mut next: Vec<u32> = start[scans.clone()].iter().map(|&v| v - base).collect();
        for (i, &s) in pos.iter().enumerate() {
            if let Some(n) = (s as usize)
                .checked_sub(scans.start)
                .filter(|&d| d < next.len())
            {
                let at = next[n] as usize;
                orig[at] = i as u32;
                y[at] = it[i];
                next[n] += 1;
            }
        }
    };
    #[cfg(not(target_family = "wasm"))]
    if parts.len() > 1 {
        std::thread::scope(|sc| {
            for part in parts {
                sc.spawn(move || fill(part));
            }
        });
        return;
    }
    parts.into_iter().for_each(fill);
}

/// The bisection path of `Slab::add_trace`: per scan, the peaks of the table positions `a..b`, found from the cursor `cur` (per scan, where
/// the last window began: windows come in ascending order of m/z, so the next one starts at or after it).
fn bisect_into(g: &ByScan, cur: &mut [u32], a: usize, b: usize, w0: usize, y: &mut [f64]) {
    let w1 = w0 + y.len();
    for s in w0..w1.min(cur.len()) {
        let (from, to) = (g.start[s] as usize, g.start[s + 1] as usize);
        let below = |o: &u32| (*o as usize) < a;
        let mut k = cur[s] as usize;
        if k > from && g.orig[k - 1] as usize >= a {
            // a window that starts before the last one: look again from the start of the scan
            k = from + g.orig[from..to].partition_point(below);
        } else {
            let mut steps = 0;
            while k < to && below(&g.orig[k]) {
                k += 1;
                steps += 1;
                if steps == 16 {
                    k += g.orig[k..to].partition_point(below);
                    break;
                }
            }
        }
        cur[s] = k as u32;
        while k < to && (g.orig[k] as usize) < b {
            y[s - w0] += g.it[k];
            k += 1;
        }
    }
}

/// Looking up the window in one scan costs about this many peaks of the plain walk.
const BISECT_COST: usize = 4;

/// The walking path of `Slab::add_trace`.
fn walk_into(pos: &[u32], it: &[f64], w0: usize, y: &mut [f64]) {
    let len = y.len();
    for (&s, &v) in pos.iter().zip(it) {
        let d = (s as usize).wrapping_sub(w0);
        if d < len {
            y[d] += v;
        }
    }
}

impl Slab {
    /// The intensities and positions of the runs `parts` of the table, one after the other (their m/z are in `mz` already, from `slab_parts`).
    fn load<R: ReadAt>(
        &mut self,
        index: &mut Index<R>,
        si: usize,
        parts: &[(u64, u64)],
    ) -> Result<()> {
        self.it.clear();
        self.pos.clear();
        self.by_scan = OnceLock::new();
        let n = self.mz.len();
        reserve(&mut self.it, n)?;
        reserve(&mut self.pos, n)?;
        let (it, pos) = (&mut self.it, &mut self.pos);
        if index.sections[si].is_view() {
            // a view leaves peaks of the run out: their m/z go too
            self.mz.clear();
            let mz = &mut self.mz;
            for &(a, b) in parts {
                index.each_peak(si, a, b, |p, m, y| {
                    mz.push(m);
                    it.push(y);
                    pos.push(p as u32);
                })?;
            }
            return Ok(());
        }
        for &(a, b) in parts {
            index.each_inten(si, a, b, |p, y| {
                it.push(y);
                pos.push(p as u32);
            })?;
        }
        Ok(())
    }
}

/// Windows of `tol` (ppm, or minus Da: `axis::half`) around the centres, as ranges for `windows`.
pub(crate) fn ppm_ranges(centres: &[f64], tol: f64) -> Vec<(f64, f64)> {
    let w = tol * 1e-6;
    centres
        .iter()
        .map(|&c| {
            if tol < 0.0 {
                (c + tol, c - tol)
            } else {
                (c * (1.0 - w), c * (1.0 + w))
            }
        })
        .collect()
}

impl Slab {
    /// The peaks of the slab by scan, built on first use (callers that share the slab between threads call `prepare` first).
    fn scans(&self) -> Result<&ByScan> {
        if let Some(g) = self.by_scan.get() {
            return Ok(g);
        }
        let built = ByScan::new(&self.pos, &self.it)?;
        let mut cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        cur.clear();
        cur.extend_from_slice(&built.start[..built.start.len() - 1]);
        Ok(self.by_scan.get_or_init(|| built))
    }

    /// Adds to `y[s - w0]` the intensity of the peaks of the table positions `a..b` that lie in scan `s`, for the scans `w0..w0 + y.len()`, in table
    /// order: the sums are the ones of walking `a..b`, found by the shorter of the two ways.
    pub(crate) fn add_trace(&self, a: usize, b: usize, w0: usize, y: &mut [f64]) -> Result<()> {
        if y.len().saturating_mul(BISECT_COST) >= b - a {
            walk_into(&self.pos[a..b], &self.it[a..b], w0, y);
            return Ok(());
        }
        let g = self.scans()?;
        let mut cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        bisect_into(g, &mut cur, a, b, w0, y);
        Ok(())
    }

    /// Builds the by-scan view now, so that `add_trace_cur` can run on several threads.
    pub(crate) fn prepare(&self) -> Result<()> {
        self.scans().map(|_| ())
    }

    /// A fresh cursor for `add_trace_cur` (empty until the slab is prepared).
    pub(crate) fn cursor(&self) -> Vec<u32> {
        self.by_scan
            .get()
            .map_or_else(Vec::new, |g| g.start[..g.start.len() - 1].to_vec())
    }

    /// `add_trace` for a thread with its own `cur` from `cursor`: the same sums; the bisection path needs a prepared slab.
    pub(crate) fn add_trace_cur(
        &self,
        cur: &mut [u32],
        a: usize,
        b: usize,
        w0: usize,
        y: &mut [f64],
    ) {
        match self.by_scan.get() {
            Some(g) if y.len().saturating_mul(BISECT_COST) < b - a => {
                bisect_into(g, cur, a, b, w0, y)
            }
            _ => walk_into(&self.pos[a..b], &self.it[a..b], w0, y),
        }
    }

    /// The table positions in `a..b` of the peaks of scan `s`, in table order (the ones of filtering `a..b` by scan), by bisection in the by-scan view.
    pub(crate) fn of_scan(&self, s: u32, a: usize, b: usize) -> Result<&[u32]> {
        let g = self.scans()?;
        let s = s as usize;
        if s + 1 >= g.start.len() {
            return Ok(&[]);
        }
        let o = &g.orig[g.start[s] as usize..g.start[s + 1] as usize];
        let from = o.partition_point(|&k| (k as usize) < a);
        let to = from + o[from..].partition_point(|&k| (k as usize) < b);
        Ok(&o[from..to])
    }

    /// Whether the trace of the scans `w0..w1` over the table positions `a..b` is served by bisection.
    pub(crate) fn bisects(len: usize, a: usize, b: usize) -> bool {
        len.saturating_mul(BISECT_COST) < b - a
    }
}

/// `f(i, lo..hi, slab)` for every range `i` (ascending by lower bound): the peaks `lo..hi` of the slab lie inside `ranges[i]`.
pub(crate) fn windows<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    ranges: &[(f64, f64)],
    max_peaks: usize,
    mut f: impl FnMut(usize, usize, usize, &Slab) -> Result<()>,
) -> Result<()> {
    windows_by_slab(index, si, ranges, max_peaks, |slab, hits| {
        hits.iter().try_for_each(|&(j, x, y)| f(j, x, y, slab))
    })
}

/// `f(slab, hits)` for every slab, with `hits` = `(i, lo, hi)` of the ranges the slab serves, in order: the same windows as `windows`,
/// handed over together so that the caller can work on them in parallel.
pub(crate) fn windows_by_slab<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    ranges: &[(f64, f64)],
    max_peaks: usize,
    mut f: impl FnMut(&Slab, &[(usize, usize, usize)]) -> Result<()>,
) -> Result<()> {
    // a high-resolution survey stores f32: the bounds are compared in f32, as the index search does
    let f4 = index.sections[si].f4;
    let cast = |v: f64| if f4 { v as f32 as f64 } else { v };
    let mut slab = Slab::default();
    let mut hits: Vec<(usize, usize, usize)> = Vec::new();
    let mut parts: Vec<(u64, u64)> = Vec::new();
    let mut i = 0;
    while i < ranges.len() {
        slab.mz.clear();
        let j = slab_parts(
            index,
            si,
            &ranges[i..],
            max_peaks as u64,
            &mut parts,
            &mut slab.mz,
        )? + i;
        slab.load(index, si, &parts)?;
        hits.clear();
        for (k, r) in ranges.iter().enumerate().take(j).skip(i) {
            let (lo, hi) = (cast(r.0), cast(r.1));
            let x = slab.mz.partition_point(|&m| m < lo);
            let y = slab.mz.partition_point(|&m| m <= hi);
            hits.push((k, x, y));
        }
        f(&slab, &hits)?;
        i = j;
    }
    Ok(())
}

/// Peaks between two runs of a slab under which they are read as one (reading them costs less than another read).
const GAP: u64 = 64;

/// The runs of the table a slab reads for the first ranges of `ranges` (sorted by lower bound), in `parts`, and how many ranges they serve:
/// every peak of each of those ranges (always the first, whatever its size), and at most `max_peaks` peaks in all. The runs ascend and do not
/// overlap, so the slab stays sorted by m/z and a range finds the same peaks, in the same order, as in the whole table. Their m/z go to `mz`
/// as they are found, while the blocks the search read are still in the cache of the reader.
fn slab_parts<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    ranges: &[(f64, f64)],
    max_peaks: u64,
    parts: &mut Vec<(u64, u64)>,
    mz: &mut Vec<f64>,
) -> Result<usize> {
    parts.clear();
    let mut run = (0u64, 0u64);
    let mut total = 0u64;
    let mut n = 0;
    for &(lo, hi) in ranges {
        let a = index.search(si, lo, false)?;
        let e = index.search(si, hi, true)?.max(a);
        let joins = n > 0 && a <= run.1 + GAP;
        let grow = if joins {
            e.saturating_sub(run.1)
        } else {
            e - a
        };
        if n > 0 && total + (run.1 - run.0) + grow > max_peaks {
            break;
        }
        let from = if joins { run.1 } else { a };
        index.mz_into(si, from, e, mz)?;
        if joins {
            run.1 = run.1.max(e);
        } else {
            if n > 0 {
                parts.push(run);
                total += run.1 - run.0;
            }
            run = (a, e);
        }
        n += 1;
    }
    parts.push(run);
    Ok(n)
}

#[cfg(test)]
mod tests;
