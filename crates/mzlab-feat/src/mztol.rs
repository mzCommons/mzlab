//! The m/z tolerances of the alignment and of the gap filling of a high-resolution Flow run, measured on the files of the series: the offset of each file
//! against the one with most features, and the scatter of one centroid. A tolerance is never below the preset of the step (5 ppm, span 10 ppm), so a
//! well calibrated series keeps its table; a value the plan writes wins (`Auto`). Read from the stored `.mzfeatf`, the same in site, app and CLI.

use mzlab_core::error::Result;
use mzlab_core::json::Value;

use crate::params::median;
use crate::recipe::Recipe;
use crate::slab_route::with_reader;
use crate::slabs::Stored;
use crate::store_read::{read_anchor_cols, AnchorCols};
use crate::table::FileFeatures;

/// Features looked at in each file: the strongest ones.
const STRONG: usize = 2000;
/// Two features of two files are one ion when they are the only pair within this window of m/z (ppm) and RT (minutes).
const SEARCH_PPM: f64 = 40.0;
const SEARCH_RT: f64 = 0.1;
/// Pairs a file needs to say something of its offset.
const MIN_PAIRS: usize = 20;
/// Robust sigmas of one centroid that a tolerance covers.
const SIGMAS: f64 = 3.0;
/// Centroids that weigh in the mean m/z of the shortest row (5 points, weighted by the intensity: about half of them).
const WEAKEST_POINTS: f64 = 2.5;
/// Largest tolerance proposed, ppm (the largest span is twice this).
pub const PPM_MAX: f64 = 20.0;

/// Which tolerances the plan leaves to the files (`Recipe::mz_auto`); all false outside a Flow run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Auto {
    pub align: bool,
    pub span: bool,
    pub fill: bool,
}

impl Auto {
    pub const ALL: Auto = Auto {
        align: true,
        span: true,
        fill: true,
    };
}

/// What the files of a series say of their m/z.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The offset of each file against the reference, ppm; `None` for a file with too few common ions (a blank).
    pub offsets: Vec<Option<f64>>,
    /// Robust sigma of one centroid around the m/z of its ion, ppm.
    pub sigma: f64,
    /// Pairs of features the numbers come from.
    pub pairs: usize,
}

impl Measured {
    /// Largest minus smallest offset, ppm.
    fn range(&self) -> f64 {
        let v = || self.offsets.iter().flatten().copied();
        v().fold(f64::MIN, f64::max) - v().fold(f64::MAX, f64::min)
    }

    /// `(ppm, max_ppm_span, ppm of the filling)` before the bounds of the presets: the span holds the offsets and the scatter of the weakest rows on both
    /// sides, the largest gap is half of it (as in the presets), the filling reads single centroids around the m/z of the row.
    fn tolerances(&self) -> (f64, f64, f64) {
        let row = SIGMAS * self.sigma / libm::sqrt(WEAKEST_POINTS);
        let span = self.range() + 2.0 * row;
        (span / 2.0, span, self.range() / 2.0 + SIGMAS * self.sigma)
    }

    /// The proof of the values, as the record of a run holds it.
    pub fn proof(&self) -> Value {
        let round = |x: f64| Value::Num(libm::round(x * 100.0) / 100.0);
        Value::Obj(vec![
            (
                "basis".into(),
                Value::Str("m/z of the strong ions the files share".into()),
            ),
            (
                "offsets_ppm".into(),
                Value::Arr(
                    self.offsets
                        .iter()
                        .map(|o| o.map_or(Value::Null, round))
                        .collect(),
                ),
            ),
            ("sigma_ppm".into(), round(self.sigma)),
            ("pairs".into(), Value::Num(self.pairs as f64)),
        ])
    }
}

/// The strongest features of file `k`, in m/z order.
fn strong(src: &mut dyn Stored, k: usize) -> Result<AnchorCols> {
    let all = with_reader(src, k, |r, size| read_anchor_cols(r, size))?;
    let mut ix: Vec<usize> = (0..all.mz.len()).collect();
    crate::sortc::by(&mut ix, |&a, &b| all.height[b].total_cmp(&all.height[a]));
    ix.truncate(STRONG);
    crate::sortc::by(&mut ix, |&a, &b| all.mz[a].total_cmp(&all.mz[b]));
    Ok(all.pick(&ix))
}

/// The only feature of `f` near (`mz`, `rt`); `None` when there is none or more than one.
fn only(f: &AnchorCols, mz: f64, rt: f32) -> Option<usize> {
    let w = mz * SEARCH_PPM * 1e-6;
    let a = f.mz.partition_point(|&m| m < mz - w);
    let mut near = (a..f.mz.len())
        .take_while(|&i| f.mz[i] <= mz + w)
        .filter(|&i| f64::from((f.rt[i] - rt).abs()) <= SEARCH_RT);
    let one = near.next()?;
    near.next().is_none().then_some(one)
}

/// The offsets and the scatter of the series; `None` when no two files share enough ions.
pub fn measure(src: &mut dyn Stored) -> Result<Option<Measured>> {
    let n = src.count();
    if n < 2 {
        return Ok(None);
    }
    let rows = crate::slab_route::rows_of(src)?;
    // the file with most features; the first of equals
    let at = (0..n).fold(0, |b, k| if rows[k] > rows[b] { k } else { b });
    let reference = strong(src, at)?;
    let (mut offsets, mut scatter) = (vec![None; n], Vec::new());
    offsets[at] = Some(0.0);
    for k in (0..n).filter(|&k| k != at) {
        let f = strong(src, k)?;
        // (error in ppm, share of the variance of one centroid that a difference of two means keeps)
        let pairs: Vec<(f64, f64)> = (0..f.mz.len())
            .filter_map(|i| {
                let j = only(&reference, f.mz[i], f.rt[i])?;
                (only(&f, reference.mz[j], reference.rt[j]) == Some(i)).then(|| {
                    let part = |p: u16| 2.0 / f64::from(p.max(1));
                    (
                        (f.mz[i] / reference.mz[j] - 1.0) * 1e6,
                        libm::sqrt(part(f.npts[i]) + part(reference.npts[j])),
                    )
                })
            })
            .collect();
        if pairs.len() < MIN_PAIRS {
            continue;
        }
        let mid = median(&mut pairs.iter().map(|p| p.0).collect::<Vec<f64>>());
        offsets[k] = Some(mid);
        scatter.extend(pairs.iter().map(|p| (p.0 - mid).abs() / p.1));
    }
    if scatter.is_empty() {
        return Ok(None);
    }
    Ok(Some(Measured {
        offsets,
        pairs: scatter.len(),
        sigma: 1.4826 * median(&mut scatter),
    }))
}

/// `r` with the m/z tolerances the plan left out measured on the series of `src`; `r` as it is on the unit axis, with every value written, and for files that
/// share too few ions.
pub fn resolved(src: &mut dyn Stored, mut r: Recipe) -> Result<Recipe> {
    let auto = std::mem::take(&mut r.mz_auto);
    if auto == Auto::default() || r.detect.axis.is_da() {
        return Ok(r);
    }
    let Some(m) = measure(src)? else {
        return Ok(r);
    };
    let (gap, span, fill) = m.tolerances();
    // to a tenth of ppm, upwards, between the preset and the ceiling
    let set = |on: bool, at: &mut f64, x: f64, most: f64| {
        if on {
            *at = (libm::ceil(x * 10.0) / 10.0).min(most).max(*at);
        }
    };
    set(auto.align, &mut r.align.ion.ppm, gap, PPM_MAX);
    set(
        auto.span,
        &mut r.align.ion.max_ppm_span,
        span,
        2.0 * PPM_MAX,
    );
    set(auto.fill, &mut r.fill.ppm, fill, PPM_MAX);
    r.mz_basis = Some(m);
    Ok(r)
}

/// `resolved` for files already in memory: the same tables stored, so the same values.
pub fn resolved_tables(feats: &[FileFeatures], r: &Recipe) -> Result<Recipe> {
    if r.mz_auto == Auto::default() || r.detect.axis.is_da() {
        return resolved(&mut Vec::<Vec<u8>>::new(), r.clone());
    }
    let mut files: Vec<Vec<u8>> = feats
        .iter()
        .map(|f| crate::store::write_file(f, r, &crate::store::Origin::default()))
        .collect();
    resolved(&mut files, r.clone())
}

#[cfg(test)]
#[path = "mztol_tests.rs"]
mod tests;
