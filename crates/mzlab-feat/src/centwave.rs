//! CentWave peak model for the ion traces of `trace` (`features.detect`, algorithm `centwave`): each region of interest (a stitched trace) is
//! rebuilt as an intensity series per scan and cut into peaks with a continuous wavelet transform (Ricker wavelet) over the expected widths.
//! Sums run in a fixed order and `exp` comes from `libm`: native and WASM give the same bits.

use mzlab_core::error::Result;

use crate::broad::{detect_broad_at, is_broad_ridge, ricker, BroadParams};
use crate::broad_gt::median;
use crate::channels::Seg;
use crate::trace_base::{filled, reserve};
use crate::trace_params::Params;

/// The old path of the peak models, which live in `trace_params` with the parameters that name them.
pub use crate::trace_params::{CentWave, Peak};

/// Number of scales between the narrowest and the widest peak.
const SCALES: usize = 6;
/// FWHM of a Gaussian over its standard deviation.
const FWHM: f64 = 2.354_820_045_030_949_3;
/// Half width of a peak, in standard deviations of the scale that found it.
const REACH: f64 = 2.5;
/// Two neighbouring apexes are two peaks only if the valley between them is lower than this fraction of the lower apex.
const RESOLVED: f64 = 0.9;
/// A valley under this fraction of the lower apex needs no proof against the noise.
const DEEP: f64 = 0.4;
/// A shallow valley is as deep as this many times the noise of a point.
const VALLEY_NOISE: f64 = 4.5;
/// Scans on each side of two apexes that also tell the noise between them.
const NOISE_SCANS: usize = 12;

/// Standard deviations (scans) of the wavelets: geometric between the narrowest and the widest peak.
fn scales(width_s: (f64, f64), dt: f64) -> Vec<f64> {
    let lo = (width_s.0 / dt / FWHM).max(0.8);
    let hi = (width_s.1 / dt / FWHM).max(lo);
    if hi <= lo * 1.01 {
        return vec![lo];
    }
    let k = libm::pow(hi / lo, 1.0 / (SCALES - 1) as f64);
    (0..SCALES).map(|i| lo * libm::pow(k, i as f64)).collect()
}

/// The Ricker wavelet of one scale: standard deviation `s` (scans), samples over `-half..=half` and the factor that normalises the response.
struct Wavelet {
    s: f64,
    half: isize,
    kernel: Vec<f64>,
    norm: f64,
}

impl Wavelet {
    fn new(s: f64) -> Wavelet {
        let half = libm::ceil(4.0 * s) as isize;
        Wavelet {
            s,
            half,
            kernel: (-half..=half).map(|d| ricker(d as f64 / s)).collect(),
            norm: 1.0 / libm::sqrt(s),
        }
    }
}

/// Sets `v` to `n` zeros, keeping its allocation when it is big enough.
fn zeroed<T: Clone + Default>(v: &mut Vec<T>, n: usize) -> Result<()> {
    v.clear();
    reserve(v, n)?;
    v.resize(n, T::default());
    Ok(())
}

/// Responses of the Ricker wavelet `w` over `y`, into `r`. Each response sums taps left-to-right so bits match a per-point dot product.
fn response(y: &[f64], w: &Wavelet, r: &mut Vec<f64>) -> Result<()> {
    let n = y.len();
    let (half, kernel, norm) = (w.half, &w.kernel, w.norm);
    r.clear();
    reserve(r, n)?;
    let edge = |t: usize| -> f64 {
        let (i0, i1) = (
            (t as isize - half).max(0) as usize,
            (t + half as usize + 1).min(n),
        );
        let j0 = (i0 as isize - t as isize + half) as usize;
        let mut acc = 0.0;
        for (v, k) in y[i0..i1].iter().zip(&kernel[j0..]) {
            acc += v * k;
        }
        acc * norm
    };
    let h = half as usize;
    let (first, last) = (h.min(n), n.saturating_sub(h).max(h.min(n)));
    for t in 0..first {
        r.push(edge(t));
    }
    const BLOCK: usize = 256;
    let mut acc = [0.0; BLOCK];
    for lo in (first..last).step_by(BLOCK) {
        let len = BLOCK.min(last - lo);
        acc[..len].fill(0.0);
        for (k, &ck) in kernel.iter().enumerate() {
            let from = lo + k - h;
            for (a, &v) in acc[..len].iter_mut().zip(&y[from..from + len]) {
                *a += v * ck;
            }
        }
        for &a in &acc[..len] {
            r.push(a * norm);
        }
    }
    for t in last..n {
        r.push(edge(t));
    }
    Ok(())
}

/// Buffers `peaks` reuses from one series to the next.
#[derive(Default)]
struct Scratch {
    /// Response of the wavelet being tried.
    r: Vec<f64>,
    /// Difference array of the points the peaks cover.
    cover: Vec<i32>,
}

/// Apexes of the series: the local maxima of the response at each scale, narrowest scale first; a wider scale adds only what the narrower
/// ones did not find nearby. The apex is the highest point of `y` within one standard deviation of the maximum.
fn apexes(y: &[f64], wavelets: &[Wavelet], r: &mut Vec<f64>) -> Result<Vec<usize>> {
    let n = y.len();
    let mut found: Vec<usize> = Vec::new();
    for w in wavelets {
        let s = w.s;
        response(y, w, r)?;
        let reach = libm::ceil(s) as usize;
        for t in 0..n {
            let left = t == 0 || r[t] >= r[t - 1];
            let right = t + 1 == n || r[t] > r[t + 1];
            if r[t] > 0.0 && left && right {
                let (a, z) = (t.saturating_sub(reach), (t + reach).min(n - 1));
                let mut apex = a;
                for i in a..=z {
                    if y[i] > y[apex] {
                        apex = i;
                    }
                }
                if !found.iter().any(|&f| f.abs_diff(apex) <= reach) {
                    found.push(apex);
                }
            }
        }
    }
    crate::sortc::ord(&mut found);
    Ok(found)
}

/// Noise of one point of `y[a..=b]`, from the fourth differences: the bend of a narrow peak almost cancels in them, a random scatter does not.
fn point_noise(y: &[f64], a: usize, b: usize) -> Result<f64> {
    let near = &y[a..=b];
    let mut d = Vec::new();
    reserve(&mut d, near.len())?;
    d.extend(
        near.windows(5)
            .map(|w| (w[0] - 4.0 * w[1] + 6.0 * w[2] - 4.0 * w[3] + w[4]).abs()),
    );
    if d.is_empty() {
        return Ok(0.0);
    }
    // 1.4826 x the median is a standard deviation, and that difference has the variance of 70 points
    Ok(1.4826 * median(&mut d) / libm::sqrt(70.0))
}

/// True when `y` has a valley between the apexes `a` and `b` that noise does not explain. The lowest point must be under `RESOLVED` of the lower apex. A
/// shallow valley must also pass the noise of a point `VALLEY_NOISE` times, on the series as it is or averaged over 3, 7, 15... scans. Apexes more than
/// `far` scans apart cannot be one peak of the range, so their valley needs no proof.
fn parted(y: &[f64], a: usize, b: usize, far: usize) -> Result<bool> {
    let (low, top) = (y[valley(y, a, b)], y[a].min(y[b]));
    if low > RESOLVED * top {
        return Ok(false);
    }
    if low <= DEEP * top || b - a > far {
        return Ok(true);
    }
    // the sums of the points before each one, from `h` scans before `a` to `h` after `b`
    let (from, to) = (a.saturating_sub(b - a), (2 * b - a).min(y.len() - 1));
    let mut sums = filled(to - from + 2, 0.0f64)?;
    for (k, v) in y[from..=to].iter().enumerate() {
        sums[k + 1] = sums[k] + v;
    }
    let around = (a.saturating_sub(NOISE_SCANS), b + NOISE_SCANS);
    let noise = point_noise(y, around.0, around.1.min(y.len() - 1))?;
    let mut right = filled(b - a + 1, 0.0f64)?;
    let mut h = 0;
    while 2 * h <= b - a {
        let mean = |t: usize| {
            let (i, j) = (t.saturating_sub(h).max(from), (t + h).min(to));
            (sums[j + 1 - from] - sums[i - from]) / (j - i + 1) as f64
        };
        let mut most = 0.0f64;
        for t in (a..=b).rev() {
            most = most.max(mean(t));
            right[t - a] = most;
        }
        let bar = VALLEY_NOISE * noise / libm::sqrt((2 * h + 1) as f64);
        let mut left = 0.0f64;
        for t in a..=b {
            let m = mean(t);
            left = left.max(m);
            let side = left.min(right[t - a]);
            if m <= RESOLVED * side && side - m >= bar {
                return Ok(true);
            }
        }
        h = 2 * h + 1;
    }
    Ok(false)
}

/// Joins the neighbours that no valley parts (`parted`): the higher apex stays.
fn resolve(y: &[f64], found: Vec<usize>, far: usize) -> Result<Vec<usize>> {
    let mut out: Vec<usize> = Vec::new();
    for f in found {
        match out.last_mut() {
            Some(last) if !parted(y, *last, f, far)? => {
                if y[f] > y[*last] {
                    *last = f;
                }
            }
            _ => out.push(f),
        }
    }
    Ok(out)
}

/// Standard deviation (scans) of the peak whose apex is `t`: the scale of the wavelet that answers most there. `apexes` cannot tell it, because every
/// wavelet has a maximum at an apex and the narrowest one takes it. With the factor 1 / s^1.5 a Gaussian answers most to the wavelet of its own width.
fn width_at(y: &[f64], t: usize, wavelets: &[Wavelet]) -> f64 {
    let mut best = (f64::NEG_INFINITY, 0.0);
    for w in wavelets {
        let i0 = t.saturating_sub(w.half as usize);
        let j0 = i0 + w.half as usize - t;
        let sum: f64 = y[i0..(t + w.half as usize + 1).min(y.len())]
            .iter()
            .zip(&w.kernel[j0..])
            .map(|(v, k)| v * k)
            .sum();
        let a = sum * w.norm / w.s;
        if a > best.0 {
            best = (a, w.s);
        }
    }
    best.1
}

/// Peaks of the series `y` as (first, apex, last) indexes, ordered by apex; adjacent peaks meet at the lowest point between their apexes.
fn peaks(
    y: &[f64],
    wavelets: &[Wavelet],
    snr: f64,
    floor: f64,
    work: &mut Scratch,
) -> Result<Vec<(usize, usize, usize)>> {
    let n = y.len();
    let widest = wavelets.iter().fold(0.0f64, |m, w| m.max(w.s));
    let skirt = libm::ceil(REACH * widest) as usize;
    let found = resolve(y, apexes(y, wavelets, &mut work.r)?, 2 * skirt)?;
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (k, &apex) in found.iter().enumerate() {
        let s = width_at(y, apex, wavelets);
        let reach = libm::ceil(REACH * s) as usize;
        let mut lo = apex.saturating_sub(reach);
        let mut hi = (apex + reach).min(n - 1);
        if k > 0 {
            lo = lo.max(valley(y, found[k - 1], apex));
        }
        if let Some(next) = found.get(k + 1) {
            hi = hi.min(valley(y, apex, *next));
        }
        out.push((lo, apex, hi));
    }
    keep_above_noise(y, out, (snr, floor), skirt, &mut work.cover)
}

/// Index of the lowest point of `y` between two apexes (the first one if several).
fn valley(y: &[f64], a: usize, b: usize) -> usize {
    let mut at = a;
    for i in a..=b {
        if y[i] < y[at] {
            at = i;
        }
    }
    at
}

/// The peaks whose height over the baseline is `snr` times the noise (at least `floor`). The noise is the spread of the points farther than `skirt` scans
/// from every apex: the flanks of a peak found by a narrow wavelet are not noise, and a short series with no such point has the noise of `floor`.
fn keep_above_noise(
    y: &[f64],
    found: Vec<(usize, usize, usize)>,
    (snr, floor): (f64, f64),
    skirt: usize,
    cover: &mut Vec<i32>,
) -> Result<Vec<(usize, usize, usize)>> {
    let n = y.len();
    // one pass over the series: the points a peak covers (its edges, or `skirt` scans around its apex) are counted on a difference array
    zeroed(cover, n + 1)?;
    for &(lo, apex, hi) in &found {
        for (from, to) in [(lo, hi), (apex.saturating_sub(skirt), apex + skirt)] {
            let to = to.min(n - 1);
            if from <= to {
                cover[from] += 1;
                cover[to + 1] -= 1;
            }
        }
    }
    let (mut sum, mut sum2, mut m) = (0.0, 0.0, 0.0);
    let mut open = 0;
    for (i, &v) in y.iter().enumerate() {
        open += cover[i];
        if open == 0 {
            sum += v;
            sum2 += v * v;
            m += 1.0;
        }
    }
    let sd = if m >= 3.0 {
        libm::sqrt(((sum2 - sum * sum / m) / (m - 1.0)).max(0.0))
    } else {
        0.0
    };
    let noise = sd.max(floor);
    Ok(found
        .into_iter()
        .filter(|&(lo, apex, hi)| (y[apex] - y[lo].min(y[hi])) >= snr * noise)
        .collect())
}

/// The series of `s`: the intensities of the slab inside the window of m/z of the segment summed per scan, and the same weighted by m/z.
pub(crate) fn series_of(
    s: &Seg,
    mz: &[f64],
    it: &[f64],
    pos: &[u32],
    p: &Params,
    cw: &CentWave,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let (mut y, mut weighted) = (Vec::new(), Vec::new());
    series_into(s, mz, it, pos, p, cw, (&mut y, &mut weighted))?;
    Ok((y, weighted))
}

/// `series_of` into buffers that keep their allocation from one segment to the next.
fn series_into(
    s: &Seg,
    mz: &[f64],
    it: &[f64],
    pos: &[u32],
    p: &Params,
    cw: &CentWave,
    (y, weighted): (&mut Vec<f64>, &mut Vec<f64>),
) -> Result<()> {
    let half = match p.axis {
        crate::axis::MassAxis::Ppm => s.mzc * cw.ppm * 1e-6,
        crate::axis::MassAxis::Da { .. } => 0.5,
    };
    let from = mz.partition_point(|&m| m < s.mzc - half);
    let to = mz.partition_point(|&m| m <= s.mzc + half);
    let len = (s.z - s.a + 1) as usize;
    zeroed(y, len)?;
    zeroed(weighted, len)?;
    for i in from..to {
        if pos[i] >= s.a && pos[i] <= s.z {
            let k = (pos[i] - s.a) as usize;
            y[k] += it[i];
            weighted[k] += it[i] * mz[i];
        }
    }
    Ok(())
}

/// Cuts every segment into the peaks of its series: the intensities of the slab inside the window of m/z of the segment, summed per scan.
/// `mz` ascending; `dt` is the median interval between scans, seconds.
pub(crate) fn refine(
    segs: Vec<Seg>,
    mz: &[f64],
    it: &[f64],
    pos: &[u32],
    dt: f64,
    p: &Params,
    cw: &CentWave,
) -> Result<Vec<Seg>> {
    let wavelets: Vec<Wavelet> = scales(cw.width_s, dt)
        .into_iter()
        .map(Wavelet::new)
        .collect();
    let mut out: Vec<Seg> = Vec::new();
    let (mut y, mut weighted, mut work) = (Vec::new(), Vec::new(), Scratch::default());
    for s in segs {
        series_into(&s, mz, it, pos, p, cw, (&mut y, &mut weighted))?;
        let len = y.len();
        // no peak can pass the height of the row or the signal-to-noise bar: the series is not worth the transform
        let top = y.iter().fold(0.0f64, |m, &v| m.max(v));
        if top < p.min_height.max(cw.snr * p.floor) {
            continue;
        }
        let mut found = peaks(&y, &wavelets, cw.snr, p.floor, &mut work)?;
        if cw.broad.enabled && len >= cw.broad.min_scans {
            let from = out.len();
            broad_segs(&s, &y, &weighted, &found, dt, &cw.broad, &mut out)?;
            drop_crests(&mut found, &y, dt, (s.a, &out[from..]))?;
        }
        for (lo, apex, hi) in found {
            let tot: f64 = y[lo..=hi].iter().sum();
            let w: f64 = weighted[lo..=hi].iter().sum();
            reserve(&mut out, 1)?;
            out.push(Seg {
                chan: s.chan,
                mzc: w / tot,
                apex: s.a + apex as u32,
                n: y[lo..=hi].iter().filter(|&&v| v > 0.0).count() as u32,
                mx: y[apex],
                tot,
                a: s.a + lo as u32,
                z: s.a + hi as u32,
                broad: false,
            });
        }
    }
    Ok(out)
}

/// Takes out of `found` the crests of the bands (of a series that starts at scan `a`): `detect_broad_at` leaves such a peak in the band, so it is already counted there.
fn drop_crests(
    found: &mut Vec<(usize, usize, usize)>,
    y: &[f64],
    dt: f64,
    (a, bands): (u32, &[Seg]),
) -> Result<()> {
    let mut k = 0;
    while k < found.len() {
        let (lo, apex, hi) = found[k];
        let at = a + apex as u32;
        let inside = bands.iter().any(|b| b.a <= at && at <= b.z);
        if inside && is_broad_ridge(y, lo, hi, dt)? {
            found.remove(k);
        } else {
            k += 1;
        }
    }
    Ok(())
}

/// Appends the broad bands of the series of `s` (the narrow peaks `found` are inpainted away first) as segments.
fn broad_segs(
    s: &Seg,
    y: &[f64],
    weighted: &[f64],
    found: &[(usize, usize, usize)],
    dt: f64,
    bp: &BroadParams,
    out: &mut Vec<Seg>,
) -> Result<()> {
    let len = y.len();
    let mut rt = filled(len, 0.0f64)?;
    let mut mz = filled(len, s.mzc)?;
    for i in 0..len {
        rt[i] = i as f64 * dt;
        if y[i] > 0.0 {
            mz[i] = weighted[i] / y[i];
        }
    }
    let narrow: Vec<(usize, usize)> = found.iter().map(|&(lo, _, hi)| (lo, hi)).collect();
    for b in detect_broad_at(&rt, &mz, y, &narrow, bp, s.a as usize)? {
        reserve(out, 1)?;
        out.push(Seg {
            chan: s.chan,
            mzc: b.mz,
            apex: s.a + b.scan_apex as u32,
            n: y[b.scan_lo..=b.scan_hi]
                .iter()
                .filter(|&&v| v > 0.0)
                .count() as u32,
            mx: b.height,
            tot: b.area,
            a: s.a + b.scan_lo as u32,
            z: s.a + b.scan_hi as u32,
            broad: true,
        });
    }
    Ok(())
}

#[cfg(test)]
mod before;

#[cfg(test)]
mod known;

#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn response_reuses_buffer_across_growing_sizes() {
    let w = Wavelet::new(1.0);
    let mut r = Vec::new();
    let small = vec![1.0; 16];
    let large = vec![2.0; 256];
    response(&small, &w, &mut r).unwrap();
    assert_eq!(r.len(), small.len());
    assert!(r.capacity() >= small.len());
    response(&large, &w, &mut r).unwrap();
    assert_eq!(r.len(), large.len());
    assert!(r.capacity() >= large.len());
}
