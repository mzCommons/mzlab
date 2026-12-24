//! The resolution read from the peaks and from the detector, on invented scans.
#![allow(clippy::unwrap_used)]
use super::super::read;
use super::*;
use crate::mzmlwrite::{MzmlWriter, Options};

/// Forty bell-shaped peaks, `width` wide at half height, sampled every `step`; `width` 0: pairs of centroids `step` apart.
fn scan(k: usize, width: f64, step: f64) -> Spectrum {
    let (mut mz, mut intensity) = (Vec::new(), Vec::new());
    for p in 0..60 {
        let top = 150.0 + 13.0 * f64::from(p) + 1e-4 * k as f64;
        let side = if width > 0.0 {
            (2.0 * width / step) as i32
        } else {
            1
        };
        for i in -side..=side {
            let d = f64::from(i) * step;
            mz.push(top + d);
            let y = if width > 0.0 {
                (-2.77 * (d / width).powi(2)).exp()
            } else {
                1.0
            };
            intensity.push((1000.0 * y) as f32);
        }
    }
    Spectrum {
        index: k,
        id: format!("scan={}", k + 1),
        level: 1,
        rt: 0.01 * k as f64,
        polarity: 1,
        profile: width > 0.0,
        mz,
        intensity,
        ..Spectrum::default()
    }
}

fn table(components: &[(&str, &str, &str)], width: f64, step: f64) -> Table {
    written(components, width, step, Options::default())
}

fn written(components: &[(&str, &str, &str)], width: f64, step: f64, o: Options) -> Table {
    let components = components
        .iter()
        .map(|(k, a, n)| (k.to_string(), a.to_string(), n.to_string()))
        .collect();
    let h = Header {
        components,
        ..Header::default()
    };
    let mut w = MzmlWriter::with_options(Vec::new(), &h, o).unwrap();
    for k in 0..20 {
        w.spectrum(&scan(k, width, step)).unwrap();
    }
    let mut data = w.finish().unwrap();
    let n = data.len() as u64;
    read(&mut data, n).unwrap()
}

const QUAD: (&str, &str, &str) = ("analyzer", "MS:1000081", "quadrupole");
const TRAP: (&str, &str, &str) = ("analyzer", "MS:1000264", "ion trap");

#[test]
fn sharp_profile_peaks_say_high_resolution_and_unit_ones_do_not() {
    for first in [&[QUAD][..], &[]] {
        let t = table(first, 0.02, 0.004);
        assert!(t.hr1 && t.rows.iter().all(|r| r.an == FROM_DATA));
        // a quadrupole sampled finely has close points too: the width decides
        for step in [0.1, 0.01] {
            assert!(!table(first, 0.6, step).hr1, "{step}");
        }
    }
}

/// A profile scan of a time of flight over a wide range takes more than 1 MB of text.
#[test]
fn the_scans_of_a_run_with_large_ones_are_looked_at() {
    let plain = Options {
        livello: 0,
        ..Options::default()
    };
    let t = written(&[], 0.02, 0.000_07, plain);
    assert!(t.rows.iter().all(|r| r.end - r.start > 1 << 20));
    assert!(t.hr1 && t.rows.iter().all(|r| r.an == FROM_DATA));
}

#[test]
fn a_lone_quadrupole_is_looked_at_and_a_sharper_name_is_not() {
    assert!(table(&[QUAD], 0.0, 0.012).hr1);
    let low = table(&[QUAD], 0.0, 0.4);
    assert!(!low.hr1 && low.rows.iter().all(|r| r.an == "SQMS"));
    assert!(!table(&[TRAP], 0.0, 0.012).hr1);
    assert!(!table(&[QUAD, QUAD, QUAD], 0.0, 0.012).hr1);
}

/// msconvert writes the first analyzer of a Q-Orbitrap in an mzXML, and its detector.
#[test]
fn an_image_current_detector_names_the_analyzer() {
    let detector = ("detector", "MS:1000624", IMAGE_CURRENT);
    let t = table(&[QUAD, detector], 0.0, 0.4);
    assert!(t.hr1 && t.rows.iter().all(|r| r.an == "FTMS"));
    let multiplier = ("detector", "MS:1000253", "electron multiplier");
    assert!(!table(&[QUAD, multiplier], 0.0, 0.4).hr1);
}

/// Few close pairs among unit gaps, as in a sparse Q-TOF run: enough for a Waters file alone.
#[test]
fn few_close_centroids_are_enough_for_a_waters_file() {
    let high = |id: &str| {
        let mut look = Look::default();
        let mut mz: Vec<f64> = (0..200).map(|i| 100.0 + f64::from(i)).collect();
        mz.extend((0..7).map(|i| 110.012 + 9.0 * f64::from(i)));
        mz.sort_by(f64::total_cmp);
        look.add(&Spectrum {
            id: id.into(),
            intensity: vec![1.0; mz.len()],
            mz,
            ..Spectrum::default()
        });
        look.high()
    };
    assert!(high("function=1 process=0 scan=4"));
    assert!(!high("controllerType=0 controllerNumber=1 scan=4"));
}
