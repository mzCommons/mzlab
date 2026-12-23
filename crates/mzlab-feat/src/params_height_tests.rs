//! The noise of a Fourier-transform file whose scans have uneven levels (`noise_of`). Invented intensities.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use super::*;

/// 120 MS1 scans of the analyzer `an`, 400 peaks each: one in four is noise at `level(scan)` within a factor of 1.3, the others are ions up to 30
/// times higher.
fn file(an: &str, level: impl Fn(usize) -> f64) -> Index<Vec<u8>> {
    let mut seed = 5u64;
    let mut unit = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(120).unwrap();
    for s in 0..120 {
        let decades = |k: usize, u: f64| {
            if k.is_multiple_of(4) {
                0.11 * u
            } else {
                1.5 * u
            }
        };
        let intensity = (0..400)
            .map(|k| (level(s) * 10f64.powf(decades(k, unit()))) as f32)
            .collect();
        w.spectrum(&Spectrum {
            index: s,
            id: format!("scan={}", s + 1),
            level: 1,
            rt: s as f64 * 0.01,
            polarity: 1,
            filter: format!("{an} + c ESI Full ms [100.0000-1000.0000]"),
            mz: (0..400).map(|k| 150.123 + 2.1 * k as f64).collect(),
            intensity,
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

/// The lump of all scans and the noise the recipe takes.
fn noises(ix: &mut Index<Vec<u8>>) -> (Noise, Noise) {
    let si = ix.section_of(1, Some(1)).unwrap();
    let h = intensity_hist(ix, si).unwrap();
    let pooled = noise_from_hist(&h).unwrap();
    (pooled, noise_of(ix, si, &h).unwrap().unwrap())
}

/// The noise climbs 30 times over from 1,000 counts.
fn climb(s: usize) -> f64 {
    1e3 * 10f64.powf(1.5 * s as f64 / 119.0)
}

#[test]
fn uneven_scans_take_the_level_of_the_single_scans() {
    let (pooled, own) = noises(&mut file("FTMS", climb));
    assert!(pooled.sigma > POOLED_SIGMA, "{pooled:?}");
    let middle = climb(60);
    assert!((0.7..1.6).contains(&(own.mode / middle)), "{own:?}");
    assert!(own.mode < pooled.mode, "{own:?} {pooled:?}");
    assert!((own.floor / own.mode / (pooled.floor / pooled.mode) - 1.0).abs() < 1e-9);
}

#[test]
fn even_scans_and_other_analyzers_keep_the_lump() {
    let (pooled, own) = noises(&mut file("FTMS", |_| 5e3));
    assert_eq!(pooled, own);
    let (pooled, own) = noises(&mut file("TOFMS", climb));
    assert_eq!(pooled, own);
}
