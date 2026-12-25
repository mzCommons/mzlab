//! The floor and the minimum height of a unit-resolution file are measured on its own intensities (`Recipe::for_index`), the numbers `estimate` proposes; an explicit
//! value wins, and a file with no noise lump keeps the constants. Synthetic data only: random peaks around 1.5e3 give a noise lump whose measured height (about 1.5e4)
//! lies above the old constant of 7e3, so a product of 1e4 is a row with the old constant and not with the measured one.

#[path = "shared/lr_file.rs"]
mod lr_file;

use lr_file::file_with;
use mzlab_core::idxread::Index;
use mzlab_feat::params_height::unit_levels;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::recipe_lr::{LR_FLOOR, LR_MIN_HEIGHT};
use mzlab_feat::series::analyse_file;

const COMPS: [(f64, f64, f64, f64); 2] = [(301.10, 6.0, 0.07, 3.0e5), (143.07, 6.0, 0.07, 1.0e4)];

fn open(idx: &[u8]) -> Index<Vec<u8>> {
    Index::open(idx.to_vec(), idx.len() as u64).unwrap()
}

fn rows_at(idx: &[u8], r: &Recipe, mz: f64) -> usize {
    let f = analyse_file(&mut open(idx), r).unwrap();
    (0..f.len())
        .filter(|&i| (f.mz[i] - (mz + 0.3)).abs() < 0.6)
        .count()
}

#[test]
fn the_levels_of_a_unit_file_are_the_measured_ones() {
    let idx = file_with(&COMPS, 5, 0.04, 0.04, 40);
    let r = Recipe::for_index_measured_in(&mut open(&idx), None).unwrap();
    let mut ix = open(&idx);
    let si = ix.section_of(1, None).unwrap();
    let l = unit_levels(&mut ix, si, false)
        .unwrap()
        .expect("a noise lump");
    assert_eq!(
        (r.detect.floor, r.detect.min_height),
        (l.floor, l.min_height)
    );
    assert_eq!(r.fill.floor, l.floor);
    assert!(l.min_height > LR_MIN_HEIGHT, "{}", l.min_height);
    assert_eq!(r.min_height_basis, Some((l.noise.mode, l.noise.sigma)));
    assert_eq!(r.floor_basis, Some((l.noise.mode, l.noise.sigma, l.sigmas)));
}

#[test]
fn a_product_between_the_old_and_the_measured_height_is_a_row_only_with_an_explicit_value() {
    let idx = file_with(&COMPS, 5, 0.04, 0.04, 40);
    let measured = Recipe::for_index_measured_in(&mut open(&idx), None).unwrap();
    assert!(
        rows_at(&idx, &measured, 301.10) >= 1,
        "the strong ion stays"
    );
    assert_eq!(
        rows_at(&idx, &measured, 143.07),
        0,
        "under the measured height"
    );
    // an explicit value of the plan wins: the old constants bring the product back
    let mut own = measured.clone();
    own.detect.min_height = LR_MIN_HEIGHT;
    own.detect.floor = LR_FLOOR;
    assert!(
        rows_at(&idx, &own, 143.07) >= 1,
        "the explicit height of 7e3"
    );
}

#[test]
fn a_file_with_no_noise_lump_keeps_the_constants() {
    // no peak at all: the histogram of the intensities is empty
    let idx = file_with(&[], 5, 0.04, 0.04, 0);
    let mut ix = open(&idx);
    let si = ix.section_of(1, None).unwrap();
    assert!(unit_levels(&mut ix, si, false).unwrap().is_none());
    let r = Recipe::for_index_measured_in(&mut open(&idx), None).unwrap();
    assert_eq!(
        (r.detect.floor, r.detect.min_height),
        (LR_FLOOR, LR_MIN_HEIGHT)
    );
    assert!(r.min_height_basis.is_none() && r.floor_basis.is_none());
}
