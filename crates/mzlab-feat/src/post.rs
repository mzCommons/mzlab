//! The last steps of the detection: the two grids are merged (`merge_grids`), the slopes of strong peaks left out (`drop_slopes`), the
//! Fourier-transform side lobes marked (`fourier_artefacts`).

use crate::quality::REASON_BROAD;
use crate::sortc;
use mzlab_core::error::Result;

use crate::axis::MassAxis;
use crate::table::{FileFeatures, FLAG_BACKGROUND, FLAG_FT_LOBE};
use crate::trace_base::reserve;

/// A feature before the grids are merged (the columns of `F`).
#[derive(Clone, Copy)]
pub(crate) struct Row {
    pub(crate) mz: f64,
    pub(crate) rt: f64,
    pub(crate) n: u32,
    pub(crate) height: f64,
    pub(crate) area: f64,
    pub(crate) apex: u32,
    pub(crate) lo: u32,
    pub(crate) hi: u32,
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) long: bool,
    pub(crate) broad: bool,
    pub(crate) grid: u8,
}

/// Whether `s` has no top of its own beside `t`: its highest scan is its edge on the side of the apex of `t`, which is `HEADLESS` times higher.
fn is_slope(s: &Row, t: &Row) -> bool {
    const HEADLESS: f64 = 2.0;
    let faces = (s.apex == s.lo && s.apex > t.apex) || (s.apex == s.hi && s.apex < t.apex);
    faces && t.height >= HEADLESS * s.height
}

/// Rows of the features seen on both grids: the one with more points stays (`_merge_grids`); with `overlap` > 0 also two traces whose scans overlap by that share of the shorter one. Returns the keep mask.
pub(crate) fn merge_grids(
    f: &[Row],
    axis: MassAxis,
    overlap: f64,
    touch: f64,
) -> Result<Vec<bool>> {
    let (rt_tol, ppm, slack) = (0.05f64, 5e-6f64, 0.02f64);
    let n = f.len();
    let mut keep = Vec::new();
    reserve(&mut keep, n)?;
    keep.resize(n, true);
    let mut o: Vec<u32> = Vec::new();
    reserve(&mut o, n)?;
    o.extend(0..n as u32);
    sortc::by(&mut o, |&a, &b| {
        f[a as usize].mz.total_cmp(&f[b as usize].mz)
    });
    for j in 1..6usize {
        if n <= j {
            break;
        }
        for t in 0..n - j {
            let (yi, xi) = (o[t] as usize, o[t + j] as usize);
            let (x, y) = (&f[xi], &f[yi]);
            let reach = if axis.is_da() {
                touch
            } else {
                x.mz * ppm * touch
            };
            let near = (x.mz - y.mz).abs() <= reach && x.grid != y.grid;
            if !near {
                continue;
            }
            let inside = (x.left >= y.left - slack && x.right <= y.right + slack)
                || (y.left >= x.left - slack && y.right <= x.right + slack);
            // scans shared, over the shorter of the two traces
            let shared = x.hi.min(y.hi) as f64 - x.lo.max(y.lo) as f64 + 1.0;
            let short = ((x.hi - x.lo).min(y.hi - y.lo) + 1) as f64;
            if (x.rt - y.rt).abs() <= rt_tol
                || inside
                || (overlap > 0.0 && shared >= overlap * short)
            {
                let (mut stays, mut goes) = if x.n <= y.n { (yi, xi) } else { (xi, yi) };
                // the longer of the two may be only the slope of the other: the one that holds the top stays
                if !axis.is_da() && is_slope(&f[stays], &f[goes]) {
                    (stays, goes) = (goes, stays);
                }
                keep[goes] = false;
            }
        }
    }
    Ok(keep)
}

/// The copies `merge_grids` leaves at high resolution: it compares only the next rows in m/z order, and two cuts of one peak can put their apexes far
/// apart. Here every row of the other grid within reach is looked at, and it goes only if a row that stays holds its scans, with the same scans and area,
/// the same top, or no top of its own. The tallest row, then the one with more area, is taken first, so no
/// row goes with nothing left in its place. `keep` loses the copies.
fn drop_copies(f: &mut [Row], touch: f64, keep: &mut [bool]) -> Result<()> {
    /// Share of a row's scans that the other holds for the two to be one cut of the signal, and of the smaller area in the larger one.
    const SAME: f64 = 0.8;
    const RT_TOL: f64 = 0.05;
    let mut by_mz: Vec<u32> = Vec::new();
    reserve(&mut by_mz, f.len())?;
    by_mz.extend((0..f.len() as u32).filter(|&i| keep[i as usize]));
    sortc::by(&mut by_mz, |&a, &b| {
        f[a as usize]
            .mz
            .total_cmp(&f[b as usize].mz)
            .then(a.cmp(&b))
    });
    let mut by_height: Vec<u32> = Vec::new();
    reserve(&mut by_height, by_mz.len())?;
    by_height.extend_from_slice(&by_mz);
    sortc::by(&mut by_height, |&a, &b| {
        let (x, y) = (&f[a as usize], &f[b as usize]);
        y.height
            .total_cmp(&x.height)
            .then(y.area.total_cmp(&x.area))
            .then(a.cmp(&b))
    });
    for &i in &by_height {
        if !keep[i as usize] {
            continue;
        }
        let s = &f[i as usize];
        let mut top = s.height;
        let reach = s.mz * 5e-6 * touch;
        let from = by_mz.partition_point(|&j| f[j as usize].mz < s.mz - reach);
        for &j in &by_mz[from..] {
            let g = &f[j as usize];
            if g.mz > s.mz + reach {
                break;
            }
            // a background row and a peak on it are two things, as a broad hump and a peak are
            if j == i
                || !keep[j as usize]
                || g.grid == s.grid
                || (g.broad, g.long) != (s.broad, s.long)
            {
                continue;
            }
            let shared = s.hi.min(g.hi) as f64 - s.lo.max(g.lo) as f64 + 1.0;
            let (mine, theirs) = ((s.hi - s.lo + 1) as f64, (g.hi - g.lo + 1) as f64);
            // `g` goes only when `s` holds its points: a longer row, which may hold a second compound, is judged when it is `s` itself
            if shared < SAME * theirs {
                continue;
            }
            let same_cut = shared >= SAME * mine && s.area.min(g.area) >= SAME * s.area.max(g.area);
            if same_cut || (s.rt - g.rt).abs() <= RT_TOL || is_slope(g, s) {
                keep[j as usize] = false;
                // the two grids cut the trace apart: the top is the higher of the two where the row that stays has that scan
                if (s.lo..=s.hi).contains(&g.apex) {
                    top = top.max(g.height);
                }
            }
        }
        f[i as usize].height = top;
    }
    Ok(())
}

/// The slope of a strong peak that became a row of its own: on a Q-TOF the m/z of an ion drifts by a few ppm where its signal falls, so the end of
/// the peak goes to the next channel, too weak beside the apex for `channels::link` to join it. Such a row has no top: its highest scan is its first
/// one after the apex of a row `RATIO` times higher within 10 ppm (its last one before that apex), inside or beside the scans of that row.
/// `keep` loses these rows.
fn drop_slopes(f: &[Row], touch: f64, keep: &mut [bool]) -> Result<()> {
    const RATIO: f64 = 10.0;
    let mut o: Vec<u32> = Vec::new();
    reserve(&mut o, f.len())?;
    o.extend((0..f.len() as u32).filter(|&i| keep[i as usize]));
    sortc::by(&mut o, |&a, &b| {
        f[a as usize].mz.total_cmp(&f[b as usize].mz)
    });
    for &i in &o {
        let r = &f[i as usize];
        if r.long || r.broad || (r.apex != r.lo && r.apex != r.hi) {
            continue;
        }
        let reach = r.mz * 1e-5 * touch;
        let from = o.partition_point(|&j| f[j as usize].mz < r.mz - reach);
        let near = o[from..].iter().map(|&j| &f[j as usize]);
        let slope = near.take_while(|t| t.mz <= r.mz + reach).any(|t| {
            let faces = if r.apex == r.lo {
                r.apex > t.apex
            } else {
                r.apex < t.apex
            };
            faces && t.height >= RATIO * r.height && r.apex + 1 >= t.lo && r.apex <= t.hi + 1
        });
        if slope {
            keep[i as usize] = false;
        }
    }
    Ok(())
}

/// Side lobes of Fourier-transform spectra (`fourier_artefacts`): a feature whose apex is within one scan of that of a feature 50 times
/// more intense, 20-200 ppm away from it.
fn fourier_artefacts(f: &[Row]) -> Result<Vec<bool>> {
    let (ratio, ppm_lo, ppm_hi) = (50.0f64, 20.0f64, 200.0f64);
    let n = f.len();
    let mut out = Vec::new();
    reserve(&mut out, n)?;
    out.resize(n, false);
    if n == 0 {
        return Ok(out);
    }
    let hmin = f
        .iter()
        .fold(f64::MAX, |m, r| if r.height < m { r.height } else { m });
    let refs: Vec<usize> = (0..n).filter(|&i| f[i].height >= ratio * hmin).collect();
    if refs.is_empty() {
        return Ok(out);
    }
    let mut o: Vec<u32> = Vec::new();
    reserve(&mut o, n)?;
    o.extend(0..n as u32);
    sortc::by(&mut o, |&a, &b| {
        f[a as usize].mz.total_cmp(&f[b as usize].mz)
    });
    for &r in &refs {
        let m = f[r].mz;
        let lo = o.partition_point(|&i| f[i as usize].mz < m * (1.0 - ppm_hi * 1e-6));
        let hi = o.partition_point(|&i| f[i as usize].mz <= m * (1.0 + ppm_hi * 1e-6));
        for &c in &o[lo..hi] {
            let c = c as usize;
            let d = (f[c].mz - m).abs() / m * 1e6;
            let da = (f[c].apex as f64 - f[r].apex as f64).abs();
            if d >= ppm_lo
                && d <= ppm_hi
                && da <= 1.0
                && f[r].height >= ratio * f[c].height
                && !fine_structure(f[c].mz - m, m)
            {
                out[c] = true;
            }
        }
    }
    Ok(out)
}

/// Whether an m/z offset from a tall row is a resolved isotope fine-structure step (15N, 33S, 34S, 18O against 13C, charge 1 to 3): such a row is a
/// real isotopologue, not a lobe. Tolerance: 3 ppm of m/z, at least 0.5 mDa.
fn fine_structure(dmz: f64, mz: f64) -> bool {
    // Da: 15N-13C, 33S-13C, 34S-13C2, 18O-13C2
    const STEPS: [f64; 4] = [0.006326, 0.003968, 0.010914, 0.002463];
    let tol = (mz * 3e-6).max(5e-4);
    (1..=3).any(|z| {
        STEPS
            .iter()
            .any(|s| (dmz.abs() - s / f64::from(z)).abs() <= tol / f64::from(z))
    })
}

/// Whether most MS1 scans of `index` (one polarity, or all) come from a Fourier-transform analyzer (`FTMS`); only then are side lobes marked.
pub(crate) fn is_fourier<R: mzlab_core::idxread::ReadAt>(
    index: &mzlab_core::idxread::Index<R>,
    polarity: Option<i8>,
) -> bool {
    let (mut ft, mut all) = (0usize, 0usize);
    for s in index
        .scans
        .iter()
        .filter(|s| s.level == 1 && polarity.is_none_or(|p| s.polarity == p || s.polarity == 0))
    {
        all += 1;
        ft += usize::from(s.an.as_deref() == Some("FTMS"));
    }
    all > 0 && ft * 2 > all
}

pub(crate) fn median_interval(rt: &[f64]) -> f64 {
    if rt.len() < 2 {
        return 1.0;
    }
    let mut d: Vec<f64> = rt.windows(2).map(|w| w[1] - w[0]).collect();
    let med = mzlab_core::signal::median_or_in(&mut d, f64::NAN);
    med * 60.0
}

/// The merged and sorted table: grids merged, side lobes marked (when `fourier`), rows in m/z order.
pub(crate) fn finish(
    rows: [Vec<Row>; 2],
    dt: f64,
    axis: MassAxis,
    (overlap, touch): (f64, f64),
    fourier: bool,
) -> Result<FileFeatures> {
    let [r0, r1] = rows;
    let mut f = r0;
    reserve(&mut f, r1.len())?;
    f.extend(r1);
    let mut keep = merge_grids(&f, axis, overlap, touch)?;
    if !axis.is_da() {
        drop_slopes(&f, touch, &mut keep)?;
        drop_copies(&mut f, touch, &mut keep)?;
    }
    let mut k = keep.iter();
    f.retain(|_| *k.next().unwrap());
    // side lobes only where a Fourier transform made the spectrum (`FTMS`): none at unit resolution, none on TOF or ion-trap files
    let art = if axis.is_da() || !fourier {
        vec![false; f.len()]
    } else {
        fourier_artefacts(&f)?
    };
    let mut idx: Vec<u32> = Vec::new();
    reserve(&mut idx, f.len())?;
    idx.extend(0..f.len() as u32);
    sortc::by(&mut idx, |&a, &b| {
        f[a as usize].mz.total_cmp(&f[b as usize].mz)
    });
    let n = f.len();
    let mut out = FileFeatures {
        dt,
        ..Default::default()
    };
    macro_rules! cols {
        ($($c:ident),*) => { $( reserve(&mut out.$c, n)?; )* };
    }
    cols!(
        mz, rt, left, right, apex, scan_lo, scan_hi, area, height, npts, flags, iso_group, charge,
        shape, snr, fwhm, asym, gaps, qreason, ms2_n, purity, area_win, family_id, role, alt
    );
    for &i in &idx {
        let r = &f[i as usize];
        out.mz.push(r.mz);
        out.rt.push(r.rt as f32);
        out.left.push(r.left as f32);
        out.right.push(r.right as f32);
        out.apex.push(r.apex);
        out.scan_lo.push(r.lo);
        out.scan_hi.push(r.hi);
        out.area.push(r.area);
        out.height.push(r.height as f32);
        out.npts.push(r.n.min(u16::MAX as u32) as u16);
        let mut fl = 0u8;
        if r.long {
            fl |= FLAG_BACKGROUND;
        }
        if art[i as usize] {
            fl |= FLAG_FT_LOBE;
        }
        out.flags.push(fl);
        out.iso_group.push(0);
        out.charge.push(0);
        out.shape.push(0.0);
        out.snr.push(0.0);
        out.fwhm.push(0.0);
        out.asym.push(0.0);
        out.gaps.push(0);
        out.qreason.push(if r.broad { REASON_BROAD } else { 0 });
        out.ms2_n.push(0);
        out.purity.push(-1.0);
        out.area_win.push(0.0);
        out.family_id.push(0);
        out.role.push(0);
        out.alt.push(0);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "post_tests.rs"]
mod tests;
