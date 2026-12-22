//! RT correction between files (`rtwarp`) on a synthetic series with a known drift: the RT of every file moves by an amount larger than the RT gap
//! of the alignment, so without correction the compounds split in several rows; with piecewise, LOESS and RANSAC every compound is one row seen in
//! all files, and the curve of a file follows the drift put in. RANSAC also holds when some anchors have a wrong RT.

use mzlab_feat::famalign::{align_ions, FamAlignParams};
use mzlab_feat::rtmap::RtParams;
use mzlab_feat::rtwarp::{warp_map, Method, WarpParams};
use mzlab_feat::table::{Aligned, FileFeatures, CELL_DETECTED, FLAG_GOOD};

const FILES: usize = 6;
const COMPOUNDS: usize = 150;

fn mz(c: usize) -> f64 {
    200.0 + 3.1 * c as f64
}

fn rt0(c: usize) -> f64 {
    1.0 + 18.0 * ((c * 37) % COMPOUNDS) as f64 / COMPOUNDS as f64
}

/// Drift of file `k` at the true RT `t`: a shift per file plus a slow wave, 0.15 min per file, 0.75 over the series (the gap of the alignment is 0.1).
fn drift(k: usize, t: f64) -> f64 {
    0.15 * k as f64 + 0.01 * k as f64 * (t / 2.5).sin()
}

/// A line only, for the RANSAC test.
fn line_drift(k: usize, t: f64) -> f64 {
    k as f64 * (0.03 + 0.004 * t)
}

fn file(k: usize, d: fn(usize, f64) -> f64, wrong: &dyn Fn(usize, usize) -> bool) -> FileFeatures {
    let mut ions: Vec<(f64, f32)> = (0..COMPOUNDS)
        .map(|c| {
            let t = rt0(c);
            let shift = if wrong(c, k) { 0.35 } else { d(k, t) };
            (mz(c), (t + shift) as f32)
        })
        .collect();
    ions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut f = FileFeatures::default();
    for (m, rt) in ions {
        f.mz.push(m);
        f.rt.push(rt);
        f.left.push(rt - 0.05);
        f.right.push(rt + 0.05);
        f.area.push(1e7);
        f.height.push(5e6);
        f.flags.push(FLAG_GOOD);
        f.role.push(0);
        f.charge.push(1);
        f.family_id.push(0);
    }
    f
}

fn series(d: fn(usize, f64) -> f64, wrong: &dyn Fn(usize, usize) -> bool) -> Vec<FileFeatures> {
    (0..FILES).map(|k| file(k, d, wrong)).collect()
}

fn params(method: Method) -> FamAlignParams {
    let mut p = FamAlignParams::default();
    p.warp.method = method;
    p.warp.coarse_gap = 1.0;
    p
}

fn align(files: &[FileFeatures], method: Method) -> Aligned {
    let refs: Vec<&FileFeatures> = files.iter().collect();
    align_ions(&refs, &params(method), &RtParams::default()).unwrap()
}

fn complete_rows(al: &Aligned) -> usize {
    (0..al.len())
        .filter(|&r| (0..FILES).all(|k| al.state[r * FILES + k] == CELL_DETECTED))
        .count()
}

#[test]
fn without_correction_the_drift_splits_the_compounds() {
    let files = series(drift, &|_, _| false);
    let al = align(&files, Method::Off);
    assert!(al.len() > COMPOUNDS + 20, "{} rows", al.len());
}

#[test]
fn every_method_gives_one_row_per_compound_seen_in_all_files() {
    let files = series(drift, &|_, _| false);
    for m in [Method::Piecewise, Method::Loess, Method::Ransac] {
        // RANSAC fits a line: the wave of the drift is too much for the default distance
        let mut p = params(m);
        p.warp.inlier = 0.06;
        let refs: Vec<&FileFeatures> = files.iter().collect();
        let al = align_ions(&refs, &p, &RtParams::default()).unwrap();
        assert_eq!(al.len(), COMPOUNDS, "{m:?}");
        assert_eq!(complete_rows(&al), COMPOUNDS, "{m:?}");
    }
}

#[test]
fn the_curve_follows_the_drift_put_in() {
    let files = series(drift, &|_, _| false);
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let p = FamAlignParams::default();
    for m in [Method::Piecewise, Method::Loess] {
        let w = WarpParams {
            method: m,
            coarse_gap: 1.0,
            ..WarpParams::default()
        };
        let map = warp_map(&refs, &p.ion, &p.rt, &w).unwrap();
        assert!(map.ok(), "{m:?}");
        let mut worst = 0.0f64;
        for c in (0..COMPOUNDS).step_by(7) {
            let t = rt0(c);
            // the reference is the median over the files of the apex RT
            let mut apex: Vec<f64> = (0..FILES).map(|k| t + drift(k, t)).collect();
            apex.sort_by(f64::total_cmp);
            let reference = (apex[FILES / 2 - 1] + apex[FILES / 2]) / 2.0;
            for k in 0..FILES {
                let want = t + drift(k, t) - reference;
                worst = worst.max((map.at(k, reference) - want).abs());
            }
        }
        assert!(worst < 0.02, "{m:?}: {worst}");
    }
}

#[test]
fn ransac_ignores_the_anchors_with_a_wrong_rt() {
    // one compound in five has the wrong RT in file 3
    let wrong = |c: usize, k: usize| k == 3 && c.is_multiple_of(5);
    let files = series(line_drift, &wrong);
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let p = FamAlignParams::default();
    let w = WarpParams {
        method: Method::Ransac,
        coarse_gap: 1.0,
        ..WarpParams::default()
    };
    let map = warp_map(&refs, &p.ion, &p.rt, &w).unwrap();
    assert!(map.ok());
    let t = 10.0;
    let mut apex: Vec<f64> = (0..FILES).map(|k| t + line_drift(k, t)).collect();
    apex.sort_by(f64::total_cmp);
    let reference = (apex[FILES / 2 - 1] + apex[FILES / 2]) / 2.0;
    let want = t + line_drift(3, t) - reference;
    assert!((map.at(3, reference) - want).abs() < 0.02);
}

#[test]
fn a_series_without_anchors_gives_an_empty_map() {
    let files = series(drift, &|_, _| false)[..2].to_vec();
    let few: Vec<FileFeatures> = files
        .iter()
        .map(|f| {
            let mut g = FileFeatures::default();
            for i in 0..2 {
                g.push_lean(f, i);
            }
            g
        })
        .collect();
    let refs: Vec<&FileFeatures> = few.iter().collect();
    let p = FamAlignParams::default();
    let w = WarpParams {
        method: Method::Loess,
        ..WarpParams::default()
    };
    let map = warp_map(&refs, &p.ion, &p.rt, &w).unwrap();
    assert!(!map.ok());
}

/// A time-of-flight batch: every row stays under the fixed floor (10 x the minimum height) but the drift is the same. The fixed floor finds no
/// anchor, the floor relative to the batch does, and the curve follows the drift.
#[test]
fn a_low_intensity_batch_still_finds_its_anchors() {
    let mut files = series(drift, &|_, _| false);
    for f in &mut files {
        f.height.iter_mut().for_each(|h| *h = 3e5);
    }
    let strong = series(drift, &|_, _| false);
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let p = params(Method::Loess);
    let rt = RtParams {
        min_height: 1e5,
        ..RtParams::default()
    };
    let map = warp_map(&refs, &p.ion, &rt, &p.warp).unwrap();
    assert!(map.ok() && map.n_anchors > 100, "{} anchors", map.n_anchors);
    // the fixed floor alone (a relative floor never lowers a batch that has anchors) would find none: 10 x 1e5 = 1e6 > 3e5
    let sref: Vec<&FileFeatures> = strong.iter().collect();
    assert!(warp_map(&sref, &p.ion, &rt, &p.warp).unwrap().ok());
}

/// 0.04 min per file: twelve files stay within the widest spread of an anchor.
fn small_drift(k: usize, t: f64) -> f64 {
    0.04 * k as f64 + 0.005 * (t / 2.5).sin()
}

/// Twelve files, four of them blanks that show a handful of features: presence of an anchor is counted over the eight real files, so the
/// anchors are found, the blanks are left out of the count and the answer names the anchors of every file.
#[test]
fn blanks_do_not_count_for_the_presence_of_an_anchor() {
    let files: Vec<FileFeatures> = (0..12)
        .map(|k| {
            let mut f = file(k, small_drift, &|_, _| false);
            f.height.iter_mut().for_each(|h| *h = 3e5);
            if k % 3 == 2 {
                let mut b = FileFeatures::default();
                for i in 0..4 {
                    b.push_lean(&f, i);
                }
                b
            } else {
                f
            }
        })
        .collect();
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let p = params(Method::Piecewise);
    let rt = RtParams {
        min_height: 1e5,
        ..RtParams::default()
    };
    let map = warp_map(&refs, &p.ion, &rt, &p.warp).unwrap();
    assert!(map.ok(), "{} anchors", map.n_anchors);
    assert_eq!(map.n_active, 8);
    assert_eq!(map.per_file.len(), 12);
    assert!(
        map.per_file[2] < 5 && map.per_file[0] > 100,
        "{:?}",
        map.per_file
    );
    let (state, why) = map.evidence();
    assert_eq!(state, "applied");
    assert!(why.contains("per file"), "{why}");
}

/// `n` compounds of height 5e6 in `FILES` files, file `k` moved by `da(k)` Da and `min * k` minutes; `at` gives (m/z, RT) of a compound.
fn plain_series(
    n: usize,
    at: impl Fn(usize) -> (f64, f64),
    da: fn(usize) -> f64,
    min: f64,
) -> Vec<FileFeatures> {
    (0..FILES)
        .map(|k| {
            let mut ions: Vec<(f64, f64)> = (0..n).map(&at).collect();
            ions.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut f = FileFeatures::default();
            for (m, rt) in ions {
                let rt = (rt + min * k as f64) as f32;
                f.mz.push(m + da(k));
                f.rt.push(rt);
                f.left.push(rt - 0.05);
                f.right.push(rt + 0.05);
                f.area.push(1e7);
                f.height.push(5e6);
                f.flags.push(FLAG_GOOD);
                f.role.push(0);
                f.charge.push(1);
                f.family_id.push(0);
            }
            f
        })
        .collect()
}

#[test]
fn a_map_that_is_off_keeps_the_anchors_it_found() {
    let map = |files: &[FileFeatures], m: Method| {
        let refs: Vec<&FileFeatures> = files.iter().collect();
        let p = params(m);
        warp_map(&refs, &p.ion, &RtParams::default(), &p.warp).unwrap()
    };
    let two = plain_series(
        2,
        |c| (300.0 + 50.0 * c as f64, 2.0 + c as f64),
        |_| 0.0,
        0.02,
    );
    for m in [Method::Piecewise, Method::Loess, Method::Ransac] {
        let off = map(&two, m);
        assert!(!off.ok() && !off.flat(), "{m:?}");
        assert_eq!((off.n_anchors, off.per_file), (2, vec![2; FILES]), "{m:?}");
    }
    // enough anchors, but all at one RT: a curve over the RT has nothing to follow
    let one_rt = plain_series(4, |c| (300.0 + 50.0 * c as f64, 2.0), |_| 0.0, 0.02);
    for m in [Method::Loess, Method::Ransac] {
        let off = map(&one_rt, m);
        assert!(!off.ok() && off.flat(), "{m:?}");
        assert_eq!(off.n_anchors, 4, "{m:?}");
        assert!(off.evidence().1.contains("all at one RT"), "{m:?}");
    }
}

struct Held(Vec<Vec<u8>>);

impl mzlab_feat::slabs::Stored for Held {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn bytes(&mut self, k: usize) -> mzlab_core::error::Result<Vec<u8>> {
        Ok(self.0[k].clone())
    }
}

/// At unit resolution an alignment in memory recentres the m/z of the files first. The map read again from the stored peaks is the one of the recentred
/// files: two compounds 0.6 Da apart, which the drift of the m/z mixes, count as two anchors.
#[test]
fn the_map_of_the_stored_peaks_is_the_one_of_the_recentred_files() {
    use mzlab_core::budget::MemBudget;
    use mzlab_feat::recipe::Recipe;
    use mzlab_feat::store::{write_file, Origin};
    let at = |c: usize| match c {
        0..20 => (200.0 + 7.0 * c as f64, 1.0 + 0.5 * c as f64),
        _ => (400.0 + 0.6 * (c - 20) as f64, 5.0),
    };
    let files = plain_series(22, at, |k| if k < FILES / 2 { 0.0 } else { 0.34 }, 0.01);
    let mut r = Recipe::lr(0.0, 1e3, 1e4);
    r.align.warp = params(Method::Loess).warp;
    let mut held = Held(
        files
            .iter()
            .map(|f| write_file(f, &r, &Origin::default()))
            .collect(),
    );
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let shifts = mzlab_feat::lrscreen_recenter::shifts(&refs, &r).unwrap();
    assert!(shifts.iter().any(|s| s.applied));
    let mut moved = files.clone();
    for (f, s) in moved.iter_mut().zip(&shifts).filter(|(_, s)| s.applied) {
        f.mz.iter_mut().for_each(|m| *m -= s.mz_da);
    }
    let of = |files: &[FileFeatures]| {
        let refs: Vec<&FileFeatures> = files.iter().collect();
        warp_map(&refs, &r.align.ion, &r.rt, &r.align.warp).unwrap()
    };
    let (run, raw) = (of(&moved), of(&files));
    assert_eq!(run.n_anchors, 22);
    assert_ne!(run, raw, "the drift of the m/z changes the map");
    let budget = MemBudget::mb(256.0);
    let note = mzlab_feat::slabs::warp_map_stored(&mut held, &budget, &r)
        .unwrap()
        .unwrap();
    assert_eq!(note, run);
}
