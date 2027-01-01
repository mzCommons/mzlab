//! Gap filling: the `fill_gaps` and `trace_area` of mzFinder. A cell of the aligned table where the detection found no
//! peak (`CELL_ABSENT`) is integrated again at the intensity floor, in the window of m/z of the reference ion of the row and in the window of RT where
//! the peak is expected (from the RT map, or from the files where the row was seen). One file is open at a time; the cells of a file are served
//! in slabs of m/z (`sweep::windows`). A filled cell gets `CELL_FILLED`: it is never counted as detected.

use crate::sortc;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::rtmap::RtMap;
use crate::sweep::{ppm_ranges, windows};
use crate::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA};
use crate::trace::Params;
use crate::trace_base::{reserve, SLAB_PEAKS};

mod flat;
mod own;
use own::own_apex;
pub(crate) use own::{Rival, Rivals};

/// Parameters of the integration (defaults of `fill_gaps` and `trace_area`).
#[derive(Clone, Copy)]
pub struct FillParams {
    pub floor: f64,
    pub ppm: f64,
    /// Half width (minutes) added to the window of RT.
    pub rt_tol: f64,
    pub min_points: usize,
    pub max_gap: usize,
    /// A trace longer than this many scans is background and is not taken.
    pub long_trace: usize,
    /// The area of a filled cell is the trapezoid on the real retention times (`area_from` = `xic` of `features.detect`), not sum x median interval.
    pub xic: bool,
    /// The area of a filled cell is measured from the base of its peak (`peak_base`, `area_base` = `foot`), as the one of a detected row.
    pub foot: bool,
    /// The m/z offset of this file, Da (`mzcal`): the windows of the rows (corrected m/z) are looked for at m/z + `mz_shift` in the raw scans. Not in the text.
    pub mz_shift: f64,
    /// `join_gap` of the alignment (0: no join) and its ppm: the filling also looks between the rows that may be joined for two apexes.
    pub join_gap: f64,
    pub join_ppm: f64,
}

// written by hand so that `xic` and `foot` appear only when on: the fingerprints of the tables without it stay the same
impl std::fmt::Debug for FillParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("FillParams");
        d.field("floor", &self.floor)
            .field("ppm", &self.ppm)
            .field("rt_tol", &self.rt_tol)
            .field("min_points", &self.min_points)
            .field("max_gap", &self.max_gap)
            .field("long_trace", &self.long_trace);
        if self.xic {
            d.field("xic", &self.xic);
        }
        if self.foot {
            d.field("foot", &self.foot);
        }
        d.finish()
    }
}

impl Default for FillParams {
    fn default() -> Self {
        FillParams {
            floor: 2e4,
            ppm: 5.0,
            rt_tol: 0.1,
            min_points: 5,
            max_gap: 2,
            long_trace: 400,
            xic: false,
            foot: false,
            mz_shift: 0.0,
            join_gap: 0.0,
            join_ppm: 5.0,
        }
    }
}

/// `np.median` of values already sorted by the caller's `total_cmp` (mean of the two middle ones for an even count).
fn median(mut v: Vec<f64>) -> f64 {
    mzlab_core::signal::median_or_in(&mut v, f64::NAN)
}

/// The same in `f32` (numpy keeps the dtype of the array).
fn median32(mut v: Vec<f32>) -> f32 {
    sortc::by(&mut v, f32::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Where the peak of `row` is expected in `file`: (centre, half width) in minutes, `None` when no file saw the row. `shifts` (empty: none): each
/// file's `rt_ref` shift, so without a usable map the centre is the median apex in the reference frame plus the shift of `file`.
pub(crate) fn expected_window(
    al: &Aligned,
    row: usize,
    file: usize,
    map: Option<&RtMap>,
    p: &FillParams,
    shifts: &[f64],
) -> Option<(f64, f64)> {
    let nf = al.n_files;
    let seen: Vec<usize> = (0..nf)
        .filter(|&j| !al.apex_rt[row * nf + j].is_nan())
        .collect();
    if seen.is_empty() {
        return None;
    }
    if let Some(m) = map.filter(|m| m.ok()) {
        let refs = seen
            .iter()
            .map(|&j| m.reference(al.apex_rt[row * nf + j] as f64, j))
            .collect();
        return Some((m.expected(median(refs), file), p.rt_tol + 2.0 * m.rms[file]));
    }
    let d = |j: usize| shifts.get(j).copied().unwrap_or(0.0);
    let centre = median32(
        seen.iter()
            .map(|&j| al.apex_rt[row * nf + j] - d(j) as f32)
            .collect(),
    );
    Some((centre as f64 + d(file), row_width(al, row) / 2.0 + p.rt_tol))
}

/// Median width (minutes) of the peaks of a row that at least one file has.
fn row_width(al: &Aligned, row: usize) -> f64 {
    let of = row * al.n_files..(row + 1) * al.n_files;
    let seen = al.apex_rt[of.clone()].iter().zip(&al.width[of]);
    f64::from(median32(
        seen.filter(|c| !c.0.is_nan()).map(|c| *c.1).collect(),
    ))
}

/// Area (counts x seconds) and apex height (counts) of the strongest peak of the row's own (`own_apex`) in the scans `t.i0..t.i1`; `y` holds the summed
/// intensity of the scans `s0..`. The height goes with the area so that a rule on `height` sees a filled cell as what was integrated, not as 0.
/// `x` is the buffer of the thresholded series, so that a file's cells share one allocation; `rt` (minutes) is aligned with `y`: with `p.xic` the area
/// is the trapezoid on it instead of the sum times `dt`, with `p.foot` the one above the base of the peak.
#[cfg(test)]
fn trace_area_in(
    y: &[f64],
    at: (usize, &[f64]),
    t: &Todo,
    rivals: &[Rival],
    dt: f64,
    p: &FillParams,
    x: &mut Vec<f64>,
) -> Option<(f64, f64)> {
    trace_fill_in(y, at, t, rivals, dt, p, x).map(|(area, height, _)| (area, height))
}

/// `trace_area_in` and whether the cell took the flat signal of its row (`flat`) instead of a peak.
fn trace_fill_in(
    y: &[f64],
    (s0, rt): (usize, &[f64]),
    t: &Todo,
    rivals: &[Rival],
    dt: f64,
    p: &FillParams,
    x: &mut Vec<f64>,
) -> Option<(f64, f64, bool)> {
    x.clear();
    x.extend(y.iter().map(|&v| if v >= p.floor { v } else { 0.0 }));
    let window = (t.i0 - s0, t.i1 - s0);
    let (a, z, flat) =
        match own_apex(x, rt, window, t.centre, rivals).and_then(|own| peak_span(x, own, p)) {
            Some((a, z)) => (a, z, false),
            None => {
                let (a, z) = flat::span(x, rt, t.centre, t.width).filter(|_| p.ppm > 0.0)?;
                (a, z, true)
            }
        };
    let seg = &x[a..=z];
    let area = if p.foot {
        crate::peak_base::area(rt, y, (a, z), dt)
    } else if p.xic {
        crate::quality::trapezoid(&rt[a..=z], seg, dt)
    } else {
        seg.iter().sum::<f64>() * dt
    };
    Some((area, seg.iter().fold(0.0, |m, &v| m.max(v)), flat))
}

/// The points (inclusive) of the peak with its top at `apex`, inside `from..=to`: it ends where more than `max_gap` scans are empty. `None`: too few
/// points, or a trace so long that it is background.
fn peak_span(
    x: &[f64],
    (apex, from, to): (usize, usize, usize),
    p: &FillParams,
) -> Option<(usize, usize)> {
    let (mut a, mut z, mut miss) = (apex, apex, 0usize);
    for j in (from..apex).rev() {
        miss = if x[j] > 0.0 { 0 } else { miss + 1 };
        if miss > p.max_gap {
            break;
        }
        if x[j] > 0.0 {
            a = j;
        }
    }
    miss = 0;
    for (j, &v) in x.iter().enumerate().take(to + 1).skip(apex + 1) {
        miss = if v > 0.0 { 0 } else { miss + 1 };
        if miss > p.max_gap {
            break;
        }
        if v > 0.0 {
            z = j;
        }
    }
    let points = x[a..=z].iter().filter(|&&v| v > 0.0).count();
    (points >= p.min_points && z - a < p.long_trace).then_some((a, z))
}

/// A cell to integrate: row, window of m/z of its reference ion, expected RT and window of scans where the apex must lie.
struct Todo {
    row: usize,
    mz: f64,
    centre: f64,
    /// Width of the row, minutes: the median of the files that have it.
    width: f64,
    i0: usize,
    i1: usize,
}

/// A cell the file cannot measure: the expected apex lies outside the RT the file acquired.
const NOT_MEASURED: f64 = f64::NAN;

/// The cells of `file` to integrate, sorted by m/z (then by row).
fn todo(
    al: &Aligned,
    file: usize,
    rt: &[f64],
    map: Option<&RtMap>,
    p: &FillParams,
    shifts: &[f64],
    na: &mut Vec<usize>,
) -> Vec<Todo> {
    let nf = al.n_files;
    let (first, last) = (rt[0], rt[rt.len() - 1]);
    let mut out = Vec::new();
    for row in (0..al.len()).filter(|&r| al.state[r * nf + file] == CELL_ABSENT) {
        let Some((c, w)) = expected_window(al, row, file, map, p, shifts) else {
            continue;
        };
        if c < first || c > last {
            na.push(row);
            continue;
        }
        let i0 = rt.partition_point(|&r| r < c - w);
        let i1 = rt.partition_point(|&r| r <= c + w);
        if i1 > i0 {
            out.push(Todo {
                row,
                mz: al.mz[row],
                centre: c,
                width: row_width(al, row),
                i0,
                i1,
            });
        }
    }
    sortc::any_by(&mut out, |a, b| {
        a.mz.total_cmp(&b.mz).then(a.row.cmp(&b.row))
    });
    out
}

/// Integrates the cells of `file` that have no peak, in the MS1 section of `index` (one polarity, `params.polarity`). Returns the number of cells
/// filled. `map`: the RT map of the series (`None` = expected RT from the median apex of the files that saw the row).
pub fn fill_file<R: ReadAt>(
    index: &mut Index<R>,
    al: &mut Aligned,
    file: usize,
    map: Option<&RtMap>,
    params: &Params,
    p: &FillParams,
) -> Result<usize> {
    let found = fill_find(index, al, file, map, params, p)?;
    Ok(fill_apply(al, file, &found))
}

/// A cell `fill_find` fills: row, area and apex height (a NaN area: the file did not measure the cell). A negative height: the cell holds the flat signal of
/// its row (#9380, `flat`), and `fill_apply` marks it.
pub type Filled = (usize, f64, f32);

/// The cells of `file` that `fill_file` fills, as (row, area, height): it reads the table (the cells of other files too, for the expected RT) and changes
/// nothing, so the files can be searched at the same time and applied in file order.
pub fn fill_find<R: ReadAt>(
    index: &mut Index<R>,
    al: &Aligned,
    file: usize,
    map: Option<&RtMap>,
    params: &Params,
    p: &FillParams,
) -> Result<Vec<Filled>> {
    fill_find_in(index, al, file, map, params, p, &[])
}

/// `fill_find` with each file's `rt_ref` shift (`rtref_align::applied`; empty: none) for the windows of a table grouped in the reference frame.
pub(crate) fn fill_find_in<R: ReadAt>(
    index: &mut Index<R>,
    al: &Aligned,
    file: usize,
    map: Option<&RtMap>,
    params: &Params,
    p: &FillParams,
    shifts: &[f64],
) -> Result<Vec<Filled>> {
    let Some(si) = index.survey_of(params.polarity) else {
        return Ok(Vec::new());
    };
    let rt: Vec<f64> = index.arrays(si)?.rt.clone();
    let nscan = rt.len();
    if nscan < 3 {
        return Ok(Vec::new());
    }
    let dt = median(rt.windows(2).map(|w| w[1] - w[0]).collect()) * 60.0;
    let mut na = Vec::new();
    let list = todo(al, file, &rt, map, p, shifts, &mut na);
    let ranges = ppm_ranges(
        &list.iter().map(|t| t.mz + p.mz_shift).collect::<Vec<_>>(),
        p.ppm,
    );
    let rivals = Rivals::new(
        al,
        file,
        |row| expected_window(al, row, file, map, p, shifts).map(|w| w.0),
        |rt| match map.filter(|m| m.ok()) {
            Some(m) => m.expected(rt, file),
            None => rt + shifts.get(file).copied().unwrap_or(0.0),
        },
    );
    let pad = p.long_trace + p.max_gap + 2;
    let max_peaks = (params.budget / 24).clamp(1024, SLAB_PEAKS);
    let mut found: Vec<Filled> = na.into_iter().map(|r| (r, NOT_MEASURED, 0.0)).collect();
    let (mut y, mut x, mut near) = (Vec::new(), Vec::new(), Vec::new());
    windows(index, si, &ranges, max_peaks, |q, a, b, slab| {
        let t = &list[q];
        let (s0, s1) = (t.i0.saturating_sub(pad), (t.i1 + pad).min(nscan));
        y.clear();
        reserve(&mut y, s1 - s0)?;
        y.resize(s1 - s0, 0.0f64);
        slab.add_trace(a, b, s0, &mut y)?;
        rivals.of(t.row, t.mz, t.centre, p.ppm, &mut near);
        if let Some((area, height, flat)) =
            trace_fill_in(&y, (s0, &rt[s0..s1]), t, &near, dt, p, &mut x)
                .filter(|&(v, _, _)| v > 0.0)
        {
            // a cell of a flat signal travels with a negative height (`fill_apply` marks it, `Aligned::flat_cell` tells it)
            let height = height as f32;
            found.push((t.row, area, if flat { -height } else { height }));
        }
        Ok(())
    })?;
    two_apex_pairs(
        index,
        si,
        al,
        file,
        (&rt, nscan),
        map,
        p,
        shifts,
        max_peaks,
        &mut found,
    )?;
    Ok(found)
}

/// Minutes read beyond the two expected apexes of a pair of rows.
const PAIR_PAD: f64 = 0.08;

/// Marks the pairs of rows that may be joined (`driftjoin::pairs`) and that this file shows as two apexes: a cell (a, -inf, b).
#[allow(clippy::too_many_arguments)]
fn two_apex_pairs<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    al: &Aligned,
    file: usize,
    (rt, nscan): (&[f64], usize),
    map: Option<&RtMap>,
    p: &FillParams,
    shifts: &[f64],
    max_peaks: usize,
    found: &mut Vec<Filled>,
) -> Result<()> {
    let mut list = crate::driftjoin::pairs(al, p.join_gap, p.join_ppm);
    if list.is_empty() {
        return Ok(());
    }
    sortc::by(&mut list, |x, y| {
        al.mz[x.0 as usize]
            .total_cmp(&al.mz[y.0 as usize])
            .then(x.cmp(y))
    });
    let at = |row: u32| {
        let cell = row as usize * al.n_files + file;
        if al.state[cell] == CELL_DETECTED {
            Some(f64::from(al.apex_rt[cell]))
        } else {
            expected_window(al, row as usize, file, map, p, shifts).map(|w| w.0)
        }
    };
    let ranges = ppm_ranges(
        &list
            .iter()
            .map(|x| al.mz[x.0 as usize] + p.mz_shift)
            .collect::<Vec<_>>(),
        p.ppm,
    );
    let mut y = Vec::new();
    windows(index, si, &ranges, max_peaks, |q, a, b, slab| {
        let (x, z) = list[q];
        let (Some(c), Some(d)) = (at(x), at(z)) else {
            return Ok(());
        };
        let s0 = rt.partition_point(|&r| r < c.min(d) - PAIR_PAD);
        let s1 = rt.partition_point(|&r| r <= c.max(d) + PAIR_PAD).min(nscan);
        if s1 < s0 + 3 {
            return Ok(());
        }
        y.clear();
        reserve(&mut y, s1 - s0)?;
        y.resize(s1 - s0, 0.0f64);
        slab.add_trace(a, b, s0, &mut y)?;
        y.iter_mut()
            .filter(|v| **v < p.floor)
            .for_each(|v| *v = 0.0);
        if crate::driftjoin::two_apexes(&y, p.floor) {
            found.push((x.min(z) as usize, f64::NEG_INFINITY, x.max(z) as f32));
        }
        Ok(())
    })
}

/// Writes the cells `fill_find` found, area and height (a NaN area is a cell the file did not measure: `CELL_NA`); returns how many were filled.
pub fn fill_apply(al: &mut Aligned, file: usize, found: &[Filled]) -> usize {
    let nf = al.n_files;
    let mut filled = 0;
    for &(row, area, height) in found {
        if area == f64::NEG_INFINITY {
            al.apart.push((row as u32, height as u32));
            continue;
        }
        let flat = height < 0.0;
        al.area[row * nf + file] = area;
        al.height[row * nf + file] = height.abs();
        if flat {
            al.apex_rt[row * nf + file] = f32::from_bits(crate::aligned::FLAT_APEX);
        }
        if area.is_nan() {
            al.state[row * nf + file] = CELL_NA;
        } else {
            al.state[row * nf + file] = CELL_FILLED;
            filled += 1;
        }
    }
    filled
}

#[cfg(test)]
#[path = "gapfill_tests.rs"]
mod tests;
