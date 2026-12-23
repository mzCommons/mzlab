//! The notice for levels far above the noise of a high-resolution file (`LEVELS_HIGH`). Invented intensities.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_feat::recipe::Recipe;

use super::{note_of, LEVELS_HIGH};

/// 30 centroided MS1 scans of the analyzer `an`: 400 noise peaks around `noise` counts within a factor of 1.3, and 40 ions 30 times higher.
fn file(an: &str, noise: f64) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(30).unwrap();
    for s in 0..30usize {
        let height = |k: usize| {
            let up = if k.is_multiple_of(11) { 30.0 } else { 1.0 };
            (noise * up * (1.0 + 0.3 * ((k * 7 + s * 3) % 10) as f64 / 10.0)) as f32
        };
        w.spectrum(&Spectrum {
            index: s,
            id: format!("scan={}", s + 1),
            level: 1,
            rt: s as f64 * 0.01,
            polarity: 1,
            filter: format!("{an} + c ESI Full ms [100.0000-1000.0000]"),
            mz: (0..440).map(|k| 150.1234 + 1.9 * k as f64).collect(),
            intensity: (0..440).map(height).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = mzlab_core::upload::prepare(&mut src, b.len() as u64, "s.mzML").unwrap();
    let idx = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0;
    let len = idx.len() as u64;
    Index::open(idx, len).unwrap()
}

#[test]
fn levels_far_above_the_noise_are_told_with_the_measured_ones() {
    let mut ix = file("TOFMS", 20.0);
    let constants = Recipe::for_index(&mut ix).unwrap();
    let n = note_of(&constants, &mut ix).notices;
    assert_eq!(n.len(), 1, "{n:?}");
    assert_eq!(n[0].key, LEVELS_HIGH);
    let of = |k: &str| n[0].params.iter().find(|p| p.0 == k).unwrap().1;
    assert_eq!(of("min_height"), constants.detect.min_height as usize);
    assert!((150..400).contains(&of("own_min")), "{n:?}");
    assert!((20..100).contains(&of("own_floor")), "{n:?}");
    // the measured levels say nothing
    let measured = Recipe::for_index_estimated_in(&mut ix, constants.detect.polarity).unwrap();
    assert!(note_of(&measured, &mut ix).notices.is_empty());
}

#[test]
fn an_orbitrap_file_with_ordinary_noise_has_no_notice() {
    let mut ix = file("FTMS", 6e3);
    let r = Recipe::for_index(&mut ix).unwrap();
    assert!(note_of(&r, &mut ix).notices.is_empty());
}
