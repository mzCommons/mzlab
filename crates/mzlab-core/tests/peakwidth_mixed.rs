//! The XIC window of a file that mixes profile and centroid scans is measured on the profile scans alone, wherever they are. Numbers invented.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::peakwidth::measured_half_ppm;
use mzlab_core::{mzidx, upload};

/// Gaussian peaks of 30 ppm, one point every 6 ppm.
fn profile_points() -> (Vec<f64>, Vec<f32>) {
    let (mut mz, mut y) = (Vec::new(), Vec::new());
    for (n, c) in [200.1, 250.2, 300.3, 350.4, 400.5].into_iter().enumerate() {
        for k in -10..=10 {
            let x = f64::from(k) * 0.2;
            mz.push(c * (1.0 + x * 30e-6));
            y.push(
                (1000.0 * (n + 1) as f64 * (-4.0 * std::f64::consts::LN_2 * x * x).exp()) as f32,
            );
        }
    }
    (mz, y)
}

/// A run of `scans` scans; the ones of `centroid` hold a few bright sticks, the others the profile.
fn width(scans: usize, centroid: impl Fn(usize) -> bool) -> Option<f64> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(scans).unwrap();
    for k in 0..scans {
        let (mz, intensity) = if centroid(k) {
            (vec![500.0, 500.4, 500.8], vec![9e6, 9e6, 9e6])
        } else {
            profile_points()
        };
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: k as f64 / 10.0,
            polarity: 1,
            profile: !centroid(k),
            mz,
            intensity,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let mut src = bytes.clone();
    let p = upload::prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let (idx, _) = mzidx::build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    measured_half_ppm(&mut Index::open(idx, len).unwrap(), 1).unwrap()
}

#[test]
fn centroid_scans_do_not_change_the_measured_width() {
    let all = width(80, |_| false).unwrap();
    assert!((29.0..=33.0).contains(&all), "{all}");
    assert_eq!(width(80, |k| k == 70), Some(all));
    // the first profile scan after the fiftieth
    assert_eq!(width(80, |k| k < 60), Some(all));
    assert_eq!(width(80, |_| true), None);
}
