//! Alignment of the features of a series of files in groups ("per ion" mode): the `align` of mzFinder.
//! The tables (sorted by m/z) are merged k ways in file order, which is the stable sort of the concatenation of Python. A chain of
//! features whose consecutive m/z gaps are below `ppm` is one slab (no group crosses its edges): it is cut where it spans more than
//! `max_ppm_span`, sorted by RT and cut where the RT gap is above `rt_gap`; so one slab is held at a time.

use crate::axis::half;
use crate::sortc;
use crate::trace_base::filled;
use mzlab_core::error::Result;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::rtmap::RtMap;
use crate::table::{Aligned, FileFeatures, CELL_ABSENT, CELL_DETECTED, FLAG_FT_LOBE};

/// Parameters of `align`. `Debug` is the text of the recipe (and so its fingerprint): `cell_snr` and `cell_window` are written only when on, so the text of every default is unchanged.
#[derive(Clone, Copy)]
pub struct AlignParams {
    pub ppm: f64,
    pub rt_gap: f64,
    pub max_ppm_span: f64,
    pub max_rt_span: Option<f64>,
    pub drop_artefacts: bool,
    /// A group with two features of the same file (two close isomers) is cut at the RT gaps above this, minutes (None: never).
    pub split_gap: Option<f64>,
    /// Neighbouring groups of one m/z that no file holds twice are joined when this close in RT, minutes: one compound cut by the drift of its
    /// RT between files (None: never; ppm tolerance only).
    pub join_gap: Option<f64>,
    /// Keep the S/N of the peak behind each detected cell (`Aligned::snr`); off by default.
    pub cell_snr: bool,
    /// Keep where the window of each detected cell starts (`Aligned::left`), to draw what was integrated; off by default.
    pub cell_window: bool,
}

impl std::fmt::Debug for AlignParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("AlignParams");
        d.field("ppm", &self.ppm)
            .field("rt_gap", &self.rt_gap)
            .field("max_ppm_span", &self.max_ppm_span)
            .field("max_rt_span", &self.max_rt_span)
            .field("drop_artefacts", &self.drop_artefacts)
            .field("split_gap", &self.split_gap);
        if self.join_gap.is_some() {
            d.field("join_gap", &self.join_gap);
        }
        if self.cell_snr {
            d.field("cell_snr", &true);
        }
        if self.cell_window {
            d.field("cell_window", &true);
        }
        d.finish()
    }
}

impl Default for AlignParams {
    fn default() -> Self {
        AlignParams {
            ppm: 5.0,
            rt_gap: 0.1,
            max_ppm_span: 10.0,
            max_rt_span: None,
            drop_artefacts: true,
            split_gap: None,
            join_gap: None,
            cell_snr: false,
            cell_window: false,
        }
    }
}

/// Files that must show two features on both sides of a cut for `split_duplicates`.
const MIN_SPLIT_FILES: i32 = 9;

/// A feature of the slab: (file, row in the file).
pub(crate) type Item = (u32, u32);

/// RT of a feature (minutes): the one of the table, or the reference RT of the map when one is given.
fn rt_of(files: &[&FileFeatures], adj: Option<&RtMap>, t: &Item) -> f64 {
    let r = files[t.0 as usize].rt[t.1 as usize] as f64;
    adj.map_or(r, |m| m.reference(r, t.0 as usize))
}

/// Alignment with the group of every feature: `group_of[file][row]` (`u32::MAX` for the rows left out).
pub struct Grouped {
    pub table: Aligned,
    pub group_of: Vec<Vec<u32>>,
}

/// Entry of the merge heap: smallest m/z first, then smallest file.
struct Head {
    mz: f64,
    file: u32,
    pos: u32,
}

impl PartialEq for Head {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Head {}
impl PartialOrd for Head {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Head {
    fn cmp(&self, o: &Self) -> Ordering {
        o.mz.total_cmp(&self.mz).then(o.file.cmp(&self.file))
    }
}

/// Walk through the rows of a file in m/z order (stable), skipping the artefacts when asked. A table that is already sorted is walked in place.
struct Cursor {
    order: Option<Vec<u32>>,
    at: usize,
}

impl Cursor {
    fn new(f: &FileFeatures) -> Cursor {
        let sorted = f.mz.windows(2).all(|w| w[0] <= w[1]);
        let order = (!sorted).then(|| {
            let mut v: Vec<u32> = (0..f.len() as u32).collect();
            sortc::by(&mut v, |&a, &b| {
                f.mz[a as usize].total_cmp(&f.mz[b as usize])
            });
            v
        });
        Cursor { order, at: 0 }
    }

    fn next(&mut self, f: &FileFeatures, drop: bool) -> Option<u32> {
        while self.at < f.len() {
            let i = self.order.as_ref().map_or(self.at as u32, |o| o[self.at]);
            self.at += 1;
            if !drop || f.flags[i as usize] & FLAG_FT_LOBE == 0 {
                return Some(i);
            }
        }
        None
    }
}

/// Reusable scratch buffers across slabs so large alignments avoid per-slab heap allocations.
#[derive(Default)]
struct SlabScratch {
    x: Vec<f64>,
    rts: Vec<f64>,
    runs: Vec<(usize, usize)>,
    groups: Vec<(usize, usize)>,
    sorted: Vec<(f64, Item)>,
    stack: Vec<(usize, usize, u32)>,
    cuts: Vec<usize>,
}

/// Cuts every run of `s.x` (sorted inside the run) wider than `max_span` at its largest internal gap, repeatedly (at most 32 passes, as Python).
/// `runs` are half-open ranges of `s.x`; the result keeps their order.
fn limit_span_into(runs: &[(usize, usize)], max_span: f64, s: &mut SlabScratch) {
    s.runs.clear();
    s.stack.clear();
    s.stack.extend(runs.iter().rev().map(|&(a, b)| (a, b, 0)));
    while let Some((a, b, depth)) = s.stack.pop() {
        if depth >= 32 || b - a < 2 || s.x[b - 1] - s.x[a] <= max_span {
            s.runs.push((a, b));
            continue;
        }
        let gap = |i: usize| s.x[i] - s.x[i - 1];
        let top = (a + 1..b).map(gap).fold(f64::MIN, f64::max);
        if top <= 0.0 {
            s.runs.push((a, b));
            continue;
        }
        s.cuts.clear();
        s.cuts.extend((a + 1..b).filter(|&i| gap(i) == top));
        s.cuts.push(b);
        let (mut from, mark) = (a, s.stack.len());
        for &c in &s.cuts {
            s.stack.push((from, c, depth + 1));
            from = c;
        }
        s.stack[mark..].reverse();
    }
}

/// Groups of one slab (`items` in m/z order): the ranges of the slab sorted by RT, in `items` order after the sort.
fn split_slab(
    files: &[&FileFeatures],
    items: &mut Vec<Item>,
    p: &AlignParams,
    adj: Option<&RtMap>,
    s: &mut SlabScratch,
) -> Result<()> {
    let mz = |t: &Item| files[t.0 as usize].mz[t.1 as usize];
    let unit = p.max_ppm_span < 0.0;
    s.x.clear();
    s.x.extend(
        items
            .iter()
            .map(|t| if unit { mz(t) } else { libm::log(mz(t)) * 1e6 }),
    );
    limit_span_into(&[(0, items.len())], p.max_ppm_span.abs(), s);
    s.rts.clear();
    s.rts.extend(items.iter().map(|t| rt_of(files, adj, t)));
    s.groups.clear();
    s.sorted.clear();
    for &(a, b) in &s.runs {
        let start = s.sorted.len();
        s.sorted.extend((a..b).map(|i| (s.rts[i], items[i])));
        sortc::by(&mut s.sorted[start..], |u, v| u.0.total_cmp(&v.0));
        let mut from = start;
        for i in start + 1..=s.sorted.len() {
            if i == s.sorted.len() || s.sorted[i].0 - s.sorted[i - 1].0 > p.rt_gap {
                s.groups.push((from, i));
                from = i;
            }
        }
        if let Some(gap) = p.join_gap.filter(|_| !unit) {
            crate::align_join::join_drifted(files, &s.sorted, &mut s.groups, start, gap);
        }
    }
    items.clear();
    items.extend(s.sorted.iter().map(|x| x.1));
    if let Some(gap) = p.split_gap {
        let groups = std::mem::take(&mut s.groups);
        s.groups = split_duplicates(files.len(), &s.sorted, groups, gap)?;
    }
    if let Some(span) = p.max_rt_span {
        s.x.clear();
        s.x.extend(s.sorted.iter().map(|x| x.0));
        let prev = std::mem::take(&mut s.groups);
        limit_span_into(&prev, span, s);
        std::mem::swap(&mut s.groups, &mut s.runs);
    }
    Ok(())
}

/// Cuts the groups where an RT gap above `gap` lies between two features of one file in at least `MIN_SPLIT_FILES` files: two ions (close
/// isomers) that the RT gap of the alignment fused; a double peak seen in one or two files only is not a second ion.
fn split_duplicates(
    nf: usize,
    sorted: &[(f64, Item)],
    groups: Vec<(usize, usize)>,
    gap: f64,
) -> Result<Vec<(usize, usize)>> {
    let mut out = Vec::with_capacity(groups.len());
    for (a, b) in groups {
        let mut by_file: Vec<(u32, usize)> = (a..b).map(|i| (sorted[i].1 .0, i)).collect();
        sortc::ord(&mut by_file);
        let mut straddle = filled(b - a + 1, 0i32)?;
        for w in by_file.chunk_by(|x, y| x.0 == y.0) {
            let (lo, hi) = (w[0].1, w[w.len() - 1].1);
            if hi > lo {
                straddle[lo + 1 - a] += 1;
                straddle[hi + 1 - a] -= 1;
            }
        }
        let (mut open, mut cuts) = (0, Vec::new());
        for i in a + 1..b {
            open += straddle[i - a];
            if open >= MIN_SPLIT_FILES && sorted[i].0 - sorted[i - 1].0 > gap {
                cuts.push(i);
            }
        }
        // one cut = two ions; more cuts are a chain of noise, left fused
        if cuts.len() != 1 || b - a > 2 * nf {
            out.push((a, b));
            continue;
        }
        out.push((a, cuts[0]));
        let from = cuts[0];
        out.push((from, b));
    }
    Ok(out)
}

struct GroupBuf {
    best: Vec<u32>,
    touched: Vec<usize>,
}

/// Appends one group to `out` (largest area per file gives apex and limits; weighted m/z and RT).
#[cfg(feature = "untargeted")]
pub(crate) fn push_group(
    files: &[&FileFeatures],
    items: &[Item],
    out: &mut Aligned,
    adj: Option<&RtMap>,
    cell_snr: bool,
    cell_window: bool,
) {
    let mut gb = GroupBuf {
        best: vec![u32::MAX; out.n_files],
        touched: Vec::with_capacity(items.len().min(out.n_files)),
    };
    push_group_with(files, items, out, adj, (cell_snr, cell_window), &mut gb);
}

fn push_group_with(
    files: &[&FileFeatures],
    items: &[Item],
    out: &mut Aligned,
    adj: Option<&RtMap>,
    (cell_snr, cell_window): (bool, bool),
    gb: &mut GroupBuf,
) {
    let (nf, base) = (out.n_files, out.area.len());
    if cell_snr {
        out.snr.resize(base + nf, f32::NAN);
    }
    out.area.resize(base + nf, 0.0);
    out.height.resize(base + nf, 0.0);
    out.apex_rt.resize(base + nf, f32::NAN);
    out.width.resize(base + nf, f32::NAN);
    if cell_window {
        out.left.resize(base + nf, f32::NAN);
    }
    out.state.resize(base + nf, CELL_ABSENT);
    gb.touched.clear();
    for &(k, i) in items {
        let (f, k, i) = (files[k as usize], k as usize, i as usize);
        if gb.best[k] == u32::MAX {
            gb.touched.push(k);
            gb.best[k] = i as u32;
        } else if f.area[i] > f.area[gb.best[k] as usize] {
            gb.best[k] = i as u32;
        }
        out.area[base + k] = out.area[base + k].max(f.area[i]);
        out.height[base + k] = out.height[base + k].max(f.height[i]);
    }
    let (mut mz, mut rt) = (AreaMean::default(), AreaMean::default());
    let mut apply = |k: usize, b: usize| {
        let f = files[k];
        out.apex_rt[base + k] = f.rt[b];
        out.width[base + k] = f.right[b] - f.left[b];
        if cell_window {
            out.left[base + k] = f.left[b];
        }
        out.state[base + k] = CELL_DETECTED;
        if cell_snr {
            out.snr[base + k] = f.snr.get(b).copied().unwrap_or(f32::NAN);
        }
        mz.add(f.mz[b], f.area[b]);
        rt.add(rt_of(files, adj, &(k as u32, b as u32)), f.area[b]);
    };
    if gb.touched.len() * 4 < nf {
        sortc::ord(&mut gb.touched); // exact ascending file order for AreaMean
        for &k in &gb.touched {
            let b = std::mem::replace(&mut gb.best[k], u32::MAX) as usize;
            apply(k, b);
        }
    } else {
        for (k, slot) in gb.best.iter_mut().enumerate() {
            if *slot != u32::MAX {
                let b = std::mem::replace(slot, u32::MAX) as usize;
                apply(k, b);
            }
        }
    }
    out.mz.push(mz.mean());
    out.rt.push(rt.mean().max(0.0));
}

/// The m/z or the RT of a row: the mean of its features weighted by their areas, summed in the order of the files. `massacc::correct` recomputes a row with it.
#[derive(Default)]
pub struct AreaMean {
    sum: f64,
    weight: f64,
    // plain sum and count, the answer when no area weighs (areas of 0, e.g. a file with a zero scan interval)
    plain: f64,
    n: u32,
}

impl AreaMean {
    pub fn add(&mut self, value: f64, area: f64) {
        self.sum += value * area;
        self.weight += area;
        self.plain += value;
        self.n += 1;
    }

    /// The area-weighted mean; without weight (all areas 0) the plain mean of the values, NaN only when nothing was added.
    pub fn mean(&self) -> f64 {
        if self.weight > 0.0 || self.n == 0 {
            self.sum / self.weight
        } else {
            self.plain / f64::from(self.n)
        }
    }

    /// Whether any area was added.
    pub fn is_empty(&self) -> bool {
        self.weight <= 0.0
    }
}

/// Aligns the files in "per ion" mode. Cells without a feature have area 0, NaN apex and width, state `CELL_ABSENT`.
pub fn align(files: &[&FileFeatures], p: &AlignParams) -> Result<Aligned> {
    Ok(align_grouped(files, p, None, false)?.table)
}

/// `align` with the RT of every feature corrected by `adj` (the reference RT of the map) and, when `record`, the group of every feature.
pub fn align_grouped(
    files: &[&FileFeatures],
    p: &AlignParams,
    adj: Option<&RtMap>,
    record: bool,
) -> Result<Grouped> {
    // Natively the groups of the first pass are kept as lists of features and replayed, so they are found once; the module in the browser keeps its
    // peak memory and finds them again.
    let keep = !cfg!(target_family = "wasm");
    let (mut kept, mut lens, mut n) = (Vec::<Item>::new(), Vec::<u32>::new(), 0usize);
    merge_groups(files, p, adj, &mut |items| {
        n += 1;
        if keep {
            kept.extend_from_slice(items);
            lens.push(items.len() as u32);
        }
    })?;
    let mut out = Grouped {
        table: Aligned::with_capacity(files.len(), n),
        group_of: if record {
            files.iter().map(|f| vec![u32::MAX; f.len()]).collect()
        } else {
            Vec::new()
        },
    };
    let mut gb = GroupBuf {
        best: vec![u32::MAX; files.len()],
        touched: Vec::with_capacity(files.len()),
    };
    let mut emit = |items: &[Item]| {
        if record {
            let g = out.table.len() as u32;
            for &(k, i) in items {
                out.group_of[k as usize][i as usize] = g;
            }
        }
        push_group_with(
            files,
            items,
            &mut out.table,
            adj,
            (p.cell_snr, p.cell_window),
            &mut gb,
        );
    };
    if keep {
        let mut at = 0;
        for len in lens {
            emit(&kept[at..at + len as usize]);
            at += len as usize;
        }
    } else {
        merge_groups(files, p, adj, &mut emit)?;
    }
    Ok(out)
}

/// Calls `sink` with the features of every group, in the order of the table (the slabs are made one at a time).
fn merge_groups(
    files: &[&FileFeatures],
    p: &AlignParams,
    adj: Option<&RtMap>,
    sink: &mut dyn FnMut(&[Item]),
) -> Result<()> {
    let mut cur: Vec<Cursor> = files.iter().map(|f| Cursor::new(f)).collect();
    let mut heap: BinaryHeap<Head> = BinaryHeap::with_capacity(files.len());
    for (k, c) in cur.iter_mut().enumerate() {
        if let Some(i) = c.next(files[k], p.drop_artefacts) {
            heap.push(Head {
                mz: files[k].mz[i as usize],
                file: k as u32,
                pos: i,
            });
        }
    }
    let mut slab: Vec<Item> = Vec::new();
    let mut scratch = SlabScratch::default();
    let mut last = f64::NAN;
    // Replace the top entry via peek_mut so each feature pays one sift-down instead of pop + push.
    while let Some(mut top) = heap.peek_mut() {
        let (mz, file, pos) = (top.mz, top.file, top.pos);
        if !slab.is_empty() && mz - last > half(mz, p.ppm) {
            flush(files, &mut slab, p, adj, &mut scratch, sink)?;
        }
        last = mz;
        slab.push((file, pos));
        let k = file as usize;
        if let Some(i) = cur[k].next(files[k], p.drop_artefacts) {
            *top = Head {
                mz: files[k].mz[i as usize],
                file,
                pos: i,
            };
        } else {
            std::collections::binary_heap::PeekMut::pop(top);
        }
    }
    flush(files, &mut slab, p, adj, &mut scratch, sink)
}

fn flush(
    files: &[&FileFeatures],
    slab: &mut Vec<Item>,
    p: &AlignParams,
    adj: Option<&RtMap>,
    scratch: &mut SlabScratch,
    sink: &mut dyn FnMut(&[Item]),
) -> Result<()> {
    if slab.is_empty() {
        return Ok(());
    }
    split_slab(files, slab, p, adj, scratch)?;
    for &(a, b) in &scratch.groups {
        sink(&slab[a..b]);
    }
    slab.clear();
    Ok(())
}
