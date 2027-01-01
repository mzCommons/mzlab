//! Whether the files of a series are too far apart in RT for one table: strong ions two files share come out more than three RT gaps apart, also after
//! the correction the alignment can make. Another gradient or column does that; one compound is then in two rows, and the empty cells are near zero.

use mzlab_core::budget::MemBudget;
use mzlab_core::error::Result;

use crate::axis::half;
use crate::recipe::{Mode, Recipe};
use crate::rtmap::RtMap;
use crate::rtwarp::Method;
use crate::slabs::{lean_ref, warp_map_stored, Stored};
use crate::sortc;
use crate::table::FileFeatures;

/// Strong peaks (by height) of a file that take part.
const STRONG: usize = 500;
/// Fewest ions two files must share to say anything about them.
const MIN_SHARED: usize = 20;

/// The file furthest from the others: `far` of the `shared` ions it has with file `reference` come out further apart than `limit` minutes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Far {
    pub file: usize,
    pub reference: usize,
    pub far: usize,
    pub shared: usize,
    pub limit: f64,
}

/// (m/z, RT) of the strong peaks of a file that are alone in their m/z, by m/z.
fn landmarks(f: &FileFeatures, ppm: f64) -> Vec<(f64, f64)> {
    let mut top: Vec<usize> = (0..f.len()).collect();
    sortc::by(&mut top, |&a, &b| {
        f.height[b].total_cmp(&f.height[a]).then(a.cmp(&b))
    });
    top.truncate(STRONG);
    sortc::by(&mut top, |&a, &b| {
        f.mz[a].total_cmp(&f.mz[b]).then(a.cmp(&b))
    });
    let near = |a: usize, b: usize| (f.mz[a] - f.mz[b]).abs() <= half(f.mz[a], ppm);
    (0..top.len())
        .filter(|&i| {
            (i == 0 || !near(top[i], top[i - 1]))
                && (i + 1 == top.len() || !near(top[i], top[i + 1]))
        })
        .map(|i| (f.mz[top[i]], f64::from(f.rt[top[i]])))
        .collect()
}

/// The file with the largest share of shared ions further than `limit` from where the file with the most ions has them, when more than a quarter.
fn worst(lm: &[Vec<(f64, f64)>], map: Option<&RtMap>, ppm: f64, limit: f64) -> Option<Far> {
    let reference = (0..lm.len()).max_by_key(|&k| (lm[k].len(), lm.len() - k))?;
    let at = |k: usize, t: f64| map.map_or(t, |m| m.reference(t, k));
    let mut out: Option<Far> = None;
    for (file, own) in lm.iter().enumerate().filter(|&(k, _)| k != reference) {
        let (mut far, mut shared) = (0usize, 0usize);
        for &(mz, rt) in &lm[reference] {
            let h = half(mz, ppm);
            let from = own.partition_point(|x| x.0 < mz - h);
            let mut hits = own[from..].iter().take_while(|x| x.0 <= mz + h);
            if let (Some(hit), None) = (hits.next(), hits.next()) {
                shared += 1;
                far += usize::from((at(file, hit.1) - at(reference, rt)).abs() > limit);
            }
        }
        let worse = out.is_none_or(|w| far * w.shared > w.far * shared);
        if shared >= MIN_SHARED && far * 4 > shared && worse {
            out = Some(Far {
                file,
                reference,
                far,
                shared,
                limit,
            });
        }
    }
    out
}

/// Whether the stored series `src` is too far apart in RT for the alignment of `r`; says it in the evidence of the recipe (`rt_far`).
pub fn far_files(src: &mut dyn Stored, budget: &MemBudget, r: &Recipe) -> Result<Option<Far>> {
    let n = src.count();
    if n < 2 || r.join.is_some() || !crate::famalign::wide_applies(&r.align.ion) {
        return Ok(None);
    }
    let ppm = r.align.ion.ppm;
    let limit = 3.0 * r.align.ion.rt_gap;
    let mut lm = Vec::with_capacity(n);
    for k in 0..n {
        lm.push(landmarks(&lean_ref(src, k, None, r)?, ppm));
    }
    let mut far = worst(&lm, None, ppm, limit);
    // only now the cost of one more alignment: does the correction of the recipe bring them together?
    let corrects = r.align.warp.on() || (r.mode == Mode::Family && r.align.use_rtmap);
    if far.is_some() && corrects {
        let mut probe = r.clone();
        probe.screen.evidence = None;
        if !probe.align.warp.on() {
            probe.align.warp.method = Method::Piecewise;
        }
        let map = warp_map_stored(src, budget, &probe)?;
        far = worst(&lm, map.as_ref().filter(|m| m.ok()), ppm, limit);
    }
    if let Some(f) = far {
        let why = format!(
            "file {}: {} of the {} strong ions it shares with file {} come out more than {:.2} min apart: another gradient or column? One compound can be in two rows",
            f.file + 1,
            f.far,
            f.shared,
            f.reference + 1,
            f.limit
        );
        crate::lrscreen::choose(r, "rt_far", "warning", why);
    }
    Ok(far)
}

#[cfg(test)]
mod tests;
