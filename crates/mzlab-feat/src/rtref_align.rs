//! `rt_ref` of `features.align`: the RT shift of each file measured on an internal reference ion (`mzlab_core::rtref`, the measure of
//! `trace xic --rt-ref`) and subtracted from its features' RT before the grouping, so the rows hold reference-frame RT. As with `rt_warp`, only the
//! RT the grouping reads moves: the cells keep the apex RT of their file. The gap filling looks for a row in each file at the row RT plus that file's
//! shift, and the RT range of a row is written around that RT (`rowmeta`). The slabs of a large series read each part of a file
//! in the reference frame (`to_ref`) and give the table of the alignment in memory. Off by default.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::routes::Routes;
use mzlab_core::rtref::Spec;

use crate::lrscreen::choose;
use crate::recipe::Recipe;
use crate::table::{Aligned, FileFeatures};

/// `MZ@RT:SPAN`: the text of a reference in the recipe and in the values of the step.
pub fn text(s: &Spec) -> String {
    format!("{}@{}:{}", s.mz, s.rt, s.span)
}

/// `off` or `MZ@RT[:SPAN]`; `None` for any other text.
pub fn parse(t: &str) -> Option<Option<Spec>> {
    if t == "off" {
        return Some(None);
    }
    Spec::parse(t).ok().map(Some)
}

/// The m/z half window the reference ion is read with: the one the alignment groups with (ppm, or Da on the unit axis).
pub fn tol(r: &Recipe, s: &Spec) -> f64 {
    crate::axis::half(s.mz, r.align.ion.ppm)
}

/// Measures the shift of each of the `n` files (`open(k)` = the index of file `k`, read with its m/z offset) and keeps it in the recipe for
/// `shifted`; a reference that is weak, clipped, ambiguous or not found moves nothing and says why. Nothing is read without `rt_ref`.
pub(crate) fn resolve<R: ReadAt>(
    n: usize,
    r: &Recipe,
    open: &mut impl FnMut(usize) -> Result<Index<R>>,
) -> Result<()> {
    let Some(spec) = r.screen.rt_ref else {
        r.screen.rt_shifts.set(Vec::new());
        return Ok(());
    };
    let tol = tol(r, &spec);
    choose(
        r,
        "rt_ref_tol",
        tol.to_string(),
        "m/z half window of features.align",
    );
    let mut all = Vec::with_capacity(n);
    for k in 0..n {
        let mut routes = Routes::new(open(k)?);
        routes.pol = r.detect.polarity;
        routes.mz_off = r.screen.offsets.get(k);
        let s = routes.rt_shift(spec, tol, 1)?;
        choose(
            r,
            "rt_ref",
            s.shift.to_string(),
            format!("file {}: {}", k + 1, s.status),
        );
        all.push(s);
    }
    r.screen
        .rt_shifts
        .set(all.iter().map(|s| s.shift).collect());
    if let Some(e) = &r.screen.evidence {
        e.with(|l| l.rt_refs = all);
    }
    Ok(())
}

/// The files with each file's shift subtracted from its RT (apex and limits), or `None` when no file moves (the caller keeps the originals).
pub(crate) fn shifted(files: &[&FileFeatures], r: &Recipe) -> Option<Vec<FileFeatures>> {
    if r.screen.rt_ref.is_none() || (0..files.len()).all(|k| r.screen.rt_shifts.get(k) == 0.0) {
        return None;
    }
    Some(
        files
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let mut f = (*f).clone();
                to_ref(&mut f, k, r);
                f
            })
            .collect(),
    )
}

/// File `k` in the reference frame: its shift taken off its RT, apex and limits (nothing without `rt_ref` or a shift). The slabs read every part of
/// a file through it, so they group what the alignment in memory groups.
pub(crate) fn to_ref(f: &mut FileFeatures, k: usize, r: &Recipe) {
    let d = r.screen.rt_shifts.get(k) as f32;
    if r.screen.rt_ref.is_none() || d == 0.0 {
        return;
    }
    for v in [&mut f.rt, &mut f.left, &mut f.right] {
        v.iter_mut().for_each(|t| *t -= d);
    }
}

/// `table` grouped from files read through `to_ref`, with its cells back in their file's RT (`restore`) when a file moved.
pub(crate) fn restored(mut table: Aligned, r: &Recipe) -> Aligned {
    if !applied(table.n_files, r).is_empty() {
        restore(&mut table, r);
    }
    table
}

/// The cells back in the RT of their file once the rows are grouped: the row RT stays in the reference frame, as with `rt_warp`.
pub(crate) fn restore(table: &mut Aligned, r: &Recipe) {
    let nf = table.n_files;
    if nf == 0 {
        return;
    }
    for (c, t) in table.apex_rt.iter_mut().enumerate() {
        let d = r.screen.rt_shifts.get(c % nf) as f32;
        if !t.is_nan() {
            *t += d;
        }
    }
}

/// Each of the `n` files' shift where the rows were grouped in the reference frame (the fill windows and the RT range of a row add or take it off);
/// empty when no file moved, so a run without `rt_ref` reads the same values as before.
pub(crate) fn applied(n: usize, r: &Recipe) -> Vec<f64> {
    if r.screen.rt_ref.is_none() {
        return Vec::new();
    }
    let v: Vec<f64> = (0..n).map(|k| r.screen.rt_shifts.get(k)).collect();
    if v.iter().all(|&d| d == 0.0) {
        Vec::new()
    } else {
        v
    }
}
