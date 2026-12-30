//! Ion traces of the MS1 peaks of one file and polarity: the `detect` of mzFinder.
//!
//! Log-ppm channels on two shifted grids; (channel, scan) cells; a segment is a run of scans in one channel that misses at most `max_gap` scans between two points.
//! Segments of neighbouring channels that cover the same scans are stitched, the two grids are merged and the Fourier-transform side
//! lobes of very intense ions are marked. The peaks come from the index in slabs of m/z (a slab ends only at a gap of 50 ppm or more
//! between two peaks above the floor, where no trace can pass), so the memory is bounded and the result does not depend on the slabs.
//! Sums run in a fixed order and `ln` comes from `libm`: native and WASM give the same bits.

use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};

use crate::broad_blank::BlankBank;
use crate::broad_gt::{share, TraceBank};
use crate::centwave::{self, Peak};
use crate::channels::{segments, stitch};
use crate::post::{finish, median_interval, Row};
use crate::table::FileFeatures;
use crate::trace_base::{reserve, BYTES_PER_PEAK};

/// The old path of the memory base, which lives in `trace_base` so that the modules that only allocate do not depend on `trace`.
pub use crate::trace_base::{FLOOR, MIN_HEIGHT, SLAB_PEAKS, TOUCH_HEIGHT};
/// The old path of the parameters of the detection, which live in `trace_params` so that `channels`, `quality` and `centwave` do not depend on `trace`.
pub use crate::trace_params::{Params, LONG_TRACE, MAX_GAP, MIN_POINTS};

mod topsnap;

pub const CHANNEL_PPM: f64 = 4e-6;
/// Scans of a series for the common mode: the shortest trace that `TraceBank` counts as persistent.
const PERSISTENT_SCANS: usize = 400;
/// A slab never ends at a smaller gap (ppm) between neighbouring peaks.
pub const SLAB_GAP_PPM: f64 = 50.0;

impl Params {
    fn slab_peaks(&self) -> usize {
        (self.budget / BYTES_PER_PEAK).clamp(1024, SLAB_PEAKS)
    }
}
/// True when the broad-band pass is on: a band longer than `long_trace` scans is then a peak, not background.
fn broad_on(p: &Params) -> bool {
    matches!(&p.peak, Peak::CentWave(cw) if cw.broad.enabled)
}

/// One slab of peaks (m/z ascending, above the floor) through both grids.
struct Slab {
    mz: Vec<f64>,
    it: Vec<f64>,
    pos: Vec<u32>,
}

fn run_slab(
    slab: &Slab,
    rt: &[f64],
    dt: f64,
    p: &Params,
    lmz: &mut Vec<f64>,
    rows: &mut [Vec<Row>; 2],
) -> Result<()> {
    if slab.mz.is_empty() {
        return Ok(());
    }
    lmz.clear();
    reserve(lmz, slab.mz.len())?;
    let den = libm::log1p(CHANNEL_PPM * p.mz_scale);
    lmz.extend(slab.mz.iter().map(|&m| p.axis.coord(m, den)));
    let (low, high) = rows.split_at_mut(1);
    let (r0, r1) = mzlab_core::spare::join2(
        || one_grid(slab, lmz, (rt, dt), p, 0, &mut low[0]),
        || one_grid(slab, lmz, (rt, dt), p, 1, &mut high[0]),
    );
    r0.and(r1)
}

/// The rows of one grid of channels (`g` 0 = unshifted, 1 = shifted by half a channel) over a slab.
fn one_grid(
    slab: &Slab,
    lmz: &[f64],
    (rt, dt): (&[f64], f64),
    p: &Params,
    g: usize,
    rows: &mut Vec<Row>,
) -> Result<()> {
    let shift = if g == 0 { 0.0f64 } else { 0.5 };
    let mut segs = Vec::new();
    segments(lmz, &slab.mz, &slab.it, &slab.pos, shift, p, &mut segs)?;
    let mut segs = stitch(segs, p)?;
    if let Peak::CentWave(cw) = &p.peak {
        segs = centwave::refine(segs, &slab.mz, &slab.it, &slab.pos, dt, p, cw)?;
    }
    for s in segs {
        if s.n >= p.points_needed(s.mx, dt) && s.mx >= p.min_height {
            if rows.len() == rows.capacity() {
                let extra = rows.capacity().max(64);
                reserve(rows, extra)?;
            }
            rows.push(Row {
                mz: s.mzc,
                rt: rt[s.apex as usize],
                n: s.n,
                height: s.mx,
                area: s.tot * dt,
                apex: s.apex,
                lo: s.a,
                hi: s.z,
                left: rt[s.a as usize],
                right: rt[s.z as usize],
                long: s.z - s.a + 1 > p.long_trace && !broad_on(p),
                broad: s.broad,
                grid: g as u8,
            });
        }
    }
    Ok(())
}

/// Ion traces of the MS1 scans of an index (one polarity, or all).
pub fn detect<R: ReadAt>(index: &mut Index<R>, p: &Params) -> Result<FileFeatures> {
    detect_with(index, p, &mut |_, _| {})
}

/// `detect` telling `progress(done, total)` how many peaks it has gone through; the traces are the same with any `progress`.
pub fn detect_with<R: ReadAt>(
    index: &mut Index<R>,
    p: &Params,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<FileFeatures> {
    let Some((rows, dt)) = grid_rows(index, p, progress)? else {
        return Ok(FileFeatures::default());
    };
    let fourier = crate::post::is_fourier(index, p.polarity);
    let touch = if p.axis.is_da() {
        p.grid_touch
    } else {
        p.mz_scale
    };
    finish(rows, dt, p.axis, (p.merge_overlap, touch), fourier)
}

/// The rows of the two grids before they are merged and the median scan interval (seconds); `None` when the file has no MS1 scans of the polarity.
/// `detect_with` finishes them; `nominal_hint` counts what a wider merge would change.
pub(crate) fn grid_rows<R: ReadAt>(
    index: &mut Index<R>,
    p: &Params,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<([Vec<Row>; 2], f64)>> {
    // the traces have no ADAP model: `detect_route` sends that recipe to `untargeted::flow`
    if let Peak::Adap(_) = &p.peak {
        return Err(Error::new("error.badRecipe"));
    }
    let Some(si) = index.survey_of(p.polarity) else {
        return Ok(None);
    };
    let rt: Vec<f64> = index.arrays(si)?.rt.clone();
    let dt = median_interval(&rt);
    let with_gt = common_mode_params(index, si, rt.len(), p)?;
    let p = with_gt.as_ref().unwrap_or(p);
    let mut rows: [Vec<Row>; 2] = [Vec::new(), Vec::new()];
    let mut lmz: Vec<f64> = Vec::new();
    each_slab(index, si, p, rt.len(), progress, &mut |slab| {
        run_slab(slab, &rt, dt, p, &mut lmz, &mut rows)
    })?;
    Ok(Some((rows, dt)))
}

/// `detect_with` for a sample whose blank run `blank` is open in the same batch: with the pointwise blank option of the broad pass on, the traces of
/// the blank are collected first and subtracted from each sample trace before the broad search. Otherwise the same as `detect_with`.
pub fn detect_with_blank<R: ReadAt, B: ReadAt>(
    index: &mut Index<R>,
    blank: &mut Index<B>,
    p: &Params,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<FileFeatures> {
    let Peak::CentWave(cw) = &p.peak else {
        return detect_with(index, p, progress);
    };
    if !(cw.broad.enabled && cw.broad.blank_pointwise) || cw.broad.blank.is_some() {
        return detect_with(index, p, progress);
    }
    let bank = blank_bank(blank, p)?;
    let mut q = p.clone();
    if let Peak::CentWave(c) = &mut q.peak {
        c.broad.blank = bank;
    }
    detect_with(index, &q, progress)
}

/// The ion traces of the blank run (unshifted grid, at least `broad.min_scans` scans long) decimated like the sample; `None` when it has none.
fn blank_bank<R: ReadAt>(index: &mut Index<R>, p: &Params) -> Result<Option<Arc<BlankBank>>> {
    let Peak::CentWave(cw) = &p.peak else {
        return Ok(None);
    };
    let Some(si) = index.survey_of(p.polarity) else {
        return Ok(None);
    };
    let rt: Vec<f64> = index.arrays(si)?.rt.clone();
    let mut bank = BlankBank::default();
    let den = libm::log1p(CHANNEL_PPM * p.mz_scale);
    let mut lmz: Vec<f64> = Vec::new();
    each_slab(index, si, p, rt.len(), &mut |_, _| {}, &mut |slab| {
        if slab.mz.is_empty() {
            return Ok(());
        }
        lmz.clear();
        reserve(&mut lmz, slab.mz.len())?;
        lmz.extend(slab.mz.iter().map(|&m| p.axis.coord(m, den)));
        let mut segs = Vec::new();
        segments(&lmz, &slab.mz, &slab.it, &slab.pos, 0.0, p, &mut segs)?;
        for s in stitch(segs, p)? {
            if ((s.z - s.a + 1) as usize) < cw.broad.min_scans {
                continue;
            }
            let (y, w) = centwave::series_of(&s, &slab.mz, &slab.it, &slab.pos, p, cw)?;
            let tot: f64 = y.iter().sum();
            let mz = if tot > 0.0 {
                w.iter().sum::<f64>() / tot
            } else {
                s.mzc
            };
            bank.add(mz, &rt[s.a as usize..=s.z as usize], &y, cw.broad.decimate)?;
        }
        Ok(())
    })?;
    Ok(bank.finish().map(Arc::new))
}

fn grow_slab(slab: &mut Slab) -> Result<()> {
    let extra = slab.mz.len().clamp(4096, 1 << 18);
    reserve(&mut slab.mz, extra)?;
    reserve(&mut slab.it, extra)?;
    reserve(&mut slab.pos, extra)
}

/// Same predicate as the original slab filter: NaN intensities fail `it >= floor` and are skipped.
#[inline]
fn keeps_peak(it: f64, floor: f64, pos: usize, nscan: usize) -> bool {
    it >= floor && pos < nscan
}

/// Feeds `f` the slabs of the section: peaks above the floor in m/z order, a slab ending only at a gap of `SLAB_GAP_PPM` once it is full.
fn each_slab<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    p: &Params,
    nscan: usize,
    progress: &mut dyn FnMut(usize, usize),
    f: &mut dyn FnMut(&Slab) -> Result<()>,
) -> Result<()> {
    let n_peaks = index.sections[si].n_peaks;
    let max_slab = p.slab_peaks();
    // a Fourier analyzer does not clip: its tops stay where they are
    let clips = !crate::post::is_fourier(index, p.polarity);
    let mut slab = Slab {
        mz: Vec::new(),
        it: Vec::new(),
        pos: Vec::new(),
    };
    const STEP: u64 = 1 << 16;
    let mut a = 0u64;
    let mut err: Option<Error> = None;
    while a < n_peaks {
        let b = (a + STEP).min(n_peaks);
        index.each_peak(si, a, b, |pos, mz, it| {
            if err.is_some() || !keeps_peak(it, p.floor, pos, nscan) {
                return;
            }
            if slab.mz.len() >= max_slab {
                let last = slab.mz[slab.mz.len() - 1];
                if (mz - last) / mz * 1e6 >= SLAB_GAP_PPM {
                    let res = (|| {
                        if clips {
                            topsnap::snap(&mut slab, p)?;
                        }
                        f(&slab)
                    })();
                    if let Err(e) = res {
                        err = Some(e);
                        return;
                    }
                    slab.mz.clear();
                    slab.it.clear();
                    slab.pos.clear();
                }
            }
            if (slab.mz.len() == slab.mz.capacity()
                || slab.it.len() == slab.it.capacity()
                || slab.pos.len() == slab.pos.capacity())
                && let Err(e) = grow_slab(&mut slab)
            {
                err = Some(e);
                return;
            }
            slab.mz.push(mz);
            slab.it.push(it);
            slab.pos.push(pos as u32);
        })?;
        if let Some(e) = err {
            return Err(e);
        }
        a = b;
        progress(a as usize, n_peaks as usize);
    }
    if clips {
        topsnap::snap(&mut slab, p)?;
    }
    f(&slab)
}

/// With the common-mode option of the broad pass on: the parameters with the gradient mode G(t) of the file in `broad.common`, found by a first pass
/// over the persistent traces of the unshifted grid. `None` when the option is off or the file has too few of them.
fn common_mode_params<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    nscan: usize,
    p: &Params,
) -> Result<Option<Params>> {
    let Peak::CentWave(cw) = &p.peak else {
        return Ok(None);
    };
    if !(cw.broad.enabled && cw.broad.gt) || cw.broad.common.is_some() {
        return Ok(None);
    }
    let mut bank = TraceBank::new(nscan, cw.broad.decimate);
    let min_len = PERSISTENT_SCANS.min(libm::ceil(0.3 * nscan as f64) as usize);
    let den = libm::log1p(CHANNEL_PPM * p.mz_scale);
    let mut lmz: Vec<f64> = Vec::new();
    each_slab(index, si, p, nscan, &mut |_, _| {}, &mut |slab| {
        if slab.mz.is_empty() {
            return Ok(());
        }
        lmz.clear();
        reserve(&mut lmz, slab.mz.len())?;
        lmz.extend(slab.mz.iter().map(|&m| p.axis.coord(m, den)));
        let mut segs = Vec::new();
        segments(&lmz, &slab.mz, &slab.it, &slab.pos, 0.0, p, &mut segs)?;
        for s in stitch(segs, p)? {
            let len = (s.z - s.a + 1) as usize;
            // the series is built only for the traces that the bank keeps (a stride of them)
            if len >= min_len && bank.offer(s.a as usize, len) {
                let (y, _) = centwave::series_of(&s, &slab.mz, &slab.it, &slab.pos, p, cw)?;
                bank.push_row(s.a as usize, &y)?;
            }
        }
        Ok(())
    })?;
    let Some(cm) = bank.finish()? else {
        return Ok(None);
    };
    let mut q = p.clone();
    if let Peak::CentWave(c) = &mut q.peak {
        c.broad.common = share(Some(cm));
    }
    Ok(Some(q))
}

#[cfg(test)]
mod tests {
    use super::keeps_peak;

    #[test]
    fn keeps_peak_skips_nan_and_below_floor_and_out_of_range() {
        assert!(keeps_peak(10.0, 10.0, 0, 5));
        assert!(keeps_peak(100.0, 10.0, 4, 5));
        assert!(keeps_peak(f64::INFINITY, 10.0, 0, 5));
        assert!(!keeps_peak(f64::NAN, 10.0, 0, 5));
        assert!(!keeps_peak(f64::NEG_INFINITY, 10.0, 0, 5));
        assert!(!keeps_peak(9.99, 10.0, 0, 5));
        assert!(!keeps_peak(100.0, 10.0, 5, 5));
    }
}
