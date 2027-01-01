//! A drift larger than the RT gap of the alignment: the map of the first alignment cannot learn it, the one of the wide alignment does (`drift_map`), and
//! a series without drift keeps the table it had. Invented peaks.

use mzlab_feat::align::AlignParams;
use mzlab_feat::axis::da;
use mzlab_feat::famalign::{align_families, FamAlignParams};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD, ROLE_M};

const IONS: usize = 120;

/// 120 strong ions over 12 minutes, each alone in its m/z, at `warp(t)` minutes.
fn file(warp: impl Fn(f64) -> f64) -> FileFeatures {
    let mut f = FileFeatures::default();
    for i in 0..IONS {
        let rt = warp(0.5 + 0.1 * i as f64) as f32;
        f.mz.push(150.0 + 3.0 * i as f64);
        f.rt.push(rt);
        f.left.push(rt - 0.04);
        f.right.push(rt + 0.04);
        f.area.push(1e7);
        f.height.push(3e6);
        f.flags.push(FLAG_GOOD);
        f.role.push(ROLE_M);
        f.charge.push(1);
        f.family_id.push(i as u32 + 1);
    }
    f
}

/// Rows of the table of two files.
fn rows(a: &FileFeatures, b: &FileFeatures, use_rtmap: bool) -> usize {
    let p = FamAlignParams {
        use_rtmap,
        ion: AlignParams::default(),
        ..FamAlignParams::default()
    };
    align_families(&[a, b], &p).unwrap().len()
}

#[test]
fn a_growing_or_bowed_drift_gives_one_row_per_ion() {
    let a = file(|t| t);
    let growing = file(|t| t * 1.03);
    let bowed = file(|t| t + 0.4 * (std::f64::consts::PI * t / 12.5).sin());
    assert!(
        rows(&a, &growing, false) > IONS + 40,
        "without a map they split"
    );
    assert_eq!(rows(&a, &growing, true), IONS);
    assert_eq!(rows(&a, &bowed, true), IONS);
}

#[test]
fn no_drift_stays_one_row_per_ion() {
    let a = file(|t| t);
    let b = file(|t| t + 0.02);
    assert_eq!(rows(&a, &b, true), IONS);
}

/// Every tenth ion gets an isomer 0.2 min later: the same m/z, its own row.
fn with_isomers(warp: impl Fn(f64) -> f64) -> FileFeatures {
    let mut f = file(&warp);
    for i in (0..IONS).step_by(10) {
        let rt = warp(0.5 + 0.1 * i as f64 + 0.2) as f32;
        f.mz.push(150.0 + 3.0 * i as f64);
        f.rt.push(rt);
        f.left.push(rt - 0.04);
        f.right.push(rt + 0.04);
        f.area.push(5e6);
        f.height.push(1e6);
        f.flags.push(FLAG_GOOD);
        f.role.push(ROLE_M);
        f.charge.push(1);
        f.family_id.push(f.mz.len() as u32);
    }
    f
}

#[test]
fn close_isomers_stay_apart_under_the_wide_map() {
    let a = with_isomers(|t| t);
    let growing = with_isomers(|t| t * 1.03);
    assert_eq!(rows(&a, &growing, true), IONS + IONS.div_ceil(10));
}

/// At unit resolution many ions share a nominal mass, so a wide search anchors different compounds: the table stays that of the first map.
#[test]
fn unit_resolution_does_not_take_the_wide_map() {
    let a = file(|t| t);
    let growing = file(|t| t * 1.03);
    let unit = FamAlignParams {
        use_rtmap: true,
        ion: AlignParams {
            ppm: da(0.35),
            max_ppm_span: da(0.7),
            ..AlignParams::default()
        },
        ..FamAlignParams::default()
    };
    assert!(align_families(&[&a, &growing], &unit).unwrap().len() > IONS + 40);
}
