//! `mzscatter` on invented files: ions of a known scatter, written as mzML and read through the index.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use super::*;
use crate::recipe::{Recipe, MZ_TOL};

/// 60 MS1 scans at high resolution with `ions` ions of one height, all with their apex in the middle; every centroid carries a normal error of `sigma` ppm.
fn file(ions: usize, sigma: f64, height: f64) -> Index<Vec<u8>> {
    file_of(ions, |_| (sigma, height))
}

/// `file` with `(sigma, height)` of each ion.
fn file_of(ions: usize, ion: impl Fn(usize) -> (f64, f64)) -> Index<Vec<u8>> {
    let idx = index_of(ions, ion);
    let len = idx.len() as u64;
    Index::open(idx, len).unwrap()
}

/// The bytes of the index of `file_of`.
pub(crate) fn index_of(ions: usize, ion: impl Fn(usize) -> (f64, f64)) -> Vec<u8> {
    let mut seed = 11u64;
    let mut unit = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(60).unwrap();
    for s in 0..60 {
        let g = (-((s as f64 - 30.0) / 4.0).powi(2) / 2.0).exp();
        let (mut mz, mut it) = (Vec::new(), Vec::new());
        for i in 0..ions {
            let (sigma, height) = ion(i);
            // sum of 12 uniforms: a normal deviate
            let z = (0..12).map(|_| unit()).sum::<f64>() - 6.0;
            mz.push((150.123 + 6.1 * i as f64) * (1.0 + z * sigma * 1e-6));
            it.push((height * g) as f32 + 1.0);
        }
        w.spectrum(&Spectrum {
            index: s,
            id: format!("scan={}", s + 1),
            level: 1,
            rt: s as f64 * 0.01,
            polarity: 1,
            filter: "TOFMS + c ESI Full ms [100.0000-1000.0000]".into(),
            mz,
            intensity: it,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = mzlab_core::upload::prepare(&mut src, b.len() as u64, "s.mzML").unwrap();
    mzlab_core::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0
}

fn sigma_of(ions: usize, sigma: f64) -> Option<(f64, usize)> {
    let mut ix = file(ions, sigma, 1e5);
    let si = ix.section_of(1, Some(1)).unwrap();
    measure(&mut ix, si, 5e4).unwrap()
}

fn recipe_of(sigma: f64) -> Recipe {
    recipe_on("TOFMS", sigma)
}

/// The recipe of a file whose survey scans name the analyzer `an`.
fn recipe_on(an: &str, sigma: f64) -> Recipe {
    let mut ix = file(120, sigma, 1e5);
    for s in std::sync::Arc::make_mut(&mut ix.scans) {
        s.an = Some(an.into());
    }
    let si = ix.section_of(1, Some(1)).unwrap();
    let mut r = Recipe::default();
    r.detect.min_height = 5e4;
    r.measure_mz_tol(&mut ix, si).unwrap();
    r
}

#[test]
fn the_scatter_of_the_file_comes_back() {
    for want in [0.5, 3.0, 6.0] {
        let (got, n) = sigma_of(120, want).unwrap();
        assert!((got / want - 1.0).abs() < 0.15, "{got} for {want}");
        assert!(n >= MIN_USED);
    }
}

#[test]
fn few_or_weak_ions_say_nothing() {
    assert!(sigma_of(MIN_IONS - 1, 3.0).is_none());
    let mut ix = file(120, 3.0, 1e5);
    let si = ix.section_of(1, Some(1)).unwrap();
    assert!(measure(&mut ix, si, 2e5).unwrap().is_none());
}

#[test]
fn a_tight_file_keeps_the_constant_and_a_wide_one_opens_every_window() {
    let (tight, base) = (recipe_of(0.5), Recipe::default());
    assert_eq!(tight.detect.mz_scale, 1.0);
    assert_eq!(tight.mz_tol_basis, None);
    assert_eq!(tight.steps.iso.tol_ppm, base.steps.iso.tol_ppm);

    let wide = recipe_of(3.0);
    let k = wide.detect.mz_scale;
    assert!((1.7..2.3).contains(&k), "{k}");
    assert!(wide.mz_tol_basis.is_some());
    assert_eq!(wide.steps.quality.window_ppm, k * MZ_TOL);
    assert_eq!(wide.steps.iso.tol_ppm, base.steps.iso.tol_ppm * k);
    assert_eq!(wide.fam.rules.ppm, base.fam.rules.ppm * k);
    // a file beyond every instrument stops at the ceiling
    assert!(recipe_of(12.0).detect.mz_scale * MZ_TOL <= TOL_MAX + 1e-9);
}

/// An Orbitrap does not scatter by tens of ppm: such an answer comes from neighbours in the window.
#[test]
fn a_fourier_file_takes_a_small_scatter_and_refuses_a_wide_one() {
    let small = recipe_on("FTMS", 2.0).detect.mz_scale * MZ_TOL;
    assert!((6.5..10.0).contains(&small), "{small}");
    let wide = recipe_on("FTMS", 6.0);
    assert_eq!(wide.detect.mz_scale, 1.0);
    assert_eq!(wide.mz_tol_basis, None);
}

#[test]
fn the_weak_ions_decide_and_the_strong_ones_only_alone() {
    // every other ion is strong and tight, the rest weak and wide, as on a time-of-flight file
    let mut ix = file_of(160, |i| if i % 2 == 0 { (0.8, 1e6) } else { (4.0, 2e3) });
    let si = ix.section_of(1, Some(1)).unwrap();
    let (weak, _) = measure(&mut ix, si, 1e3).unwrap().unwrap();
    assert!((weak / 4.0 - 1.0).abs() < 0.2, "{weak}");
    let (strong, _) = measure(&mut ix, si, 1e4).unwrap().unwrap();
    assert!((strong / 0.8 - 1.0).abs() < 0.2, "{strong}");
}
