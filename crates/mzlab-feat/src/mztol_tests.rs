//! `mztol` on invented series: files with a known offset and scatter, written as `.mzfeatf`.

use super::*;
use crate::recipe::Recipe;
use crate::store::{write_file, Origin};
use crate::table::FileFeatures;

fn stored(f: &FileFeatures) -> Vec<u8> {
    write_file(f, &Recipe::default(), &Origin::default())
}

/// 200 ions seen in every file, each file shifted by its offset; every mean m/z carries an error of `sigma` / sqrt(5) ppm (10 points, half of them weigh).
fn series(offsets: &[f64], sigma: f64) -> Vec<Vec<u8>> {
    let mut seed = 5u64;
    let mut unit = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    offsets
        .iter()
        .map(|off| {
            let mut f = FileFeatures::default();
            for i in 0..200 {
                // sum of 12 uniforms: a normal deviate
                let z: f64 = (0..12).map(|_| unit()).sum::<f64>() - 6.0;
                let ppm = off + z * sigma / 5f64.sqrt();
                f.mz.push((150.0 + 3.7 * f64::from(i)) * (1.0 + ppm * 1e-6));
                f.rt.push(1.0 + 0.05 * i as f32);
                f.height.push(1e4 + i as f32);
                f.npts.push(10);
            }
            stored(&f)
        })
        .collect()
}

fn auto() -> Recipe {
    Recipe {
        mz_auto: Auto::ALL,
        ..Recipe::default()
    }
}

#[test]
fn a_calibrated_series_keeps_the_presets() {
    let r = resolved(&mut series(&[0.0, 0.3, -0.2], 1.0), auto()).unwrap();
    assert_eq!(
        (r.align.ion.ppm, r.align.ion.max_ppm_span, r.fill.ppm),
        (5.0, 10.0, 5.0)
    );
    assert_eq!(r.table_text(), Recipe::default().table_text());
}

#[test]
fn the_tolerances_hold_the_offsets_and_the_scatter() {
    let r = resolved(&mut series(&[0.0, 6.0, -5.0], 3.0), auto()).unwrap();
    let m = r.mz_basis.as_ref().unwrap();
    assert!((m.sigma - 3.0).abs() < 0.6, "{m:?}");
    assert!((m.range() - 11.0).abs() < 0.8, "{m:?}");
    assert!(r.align.ion.max_ppm_span > 19.0 && r.align.ion.max_ppm_span < 26.0);
    assert!(r.fill.ppm > 12.0 && r.fill.ppm < 17.0, "{}", r.fill.ppm);
}

#[test]
fn a_written_value_and_a_recipe_outside_a_flow_are_left_alone() {
    let mut files = series(&[0.0, 6.0, -5.0], 3.0);
    let plain = resolved(&mut files, Recipe::default()).unwrap();
    assert_eq!(plain.table_text(), Recipe::default().table_text());
    let mut r = auto();
    let written = [("ppm".to_string(), Value::Num(3.0))];
    crate::steps::recipe_map::apply(&mut r, "features.align", &written).unwrap();
    let r = resolved(&mut files, r).unwrap();
    assert_eq!(r.align.ion.ppm, 3.0);
    assert!(r.align.ion.max_ppm_span > 10.0);
}

#[test]
fn files_with_no_common_ions_keep_the_presets() {
    let mut files = series(&[0.0], 1.0);
    files.push(stored(&FileFeatures::default()));
    let r = resolved(&mut files, auto()).unwrap();
    assert_eq!(r.table_text(), Recipe::default().table_text());
    assert!(r.mz_basis.is_none());
}
