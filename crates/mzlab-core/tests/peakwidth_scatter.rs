//! The XIC window of a centroid file follows the scatter of the m/z of its ions between scans. Numbers invented.

use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::peakwidth::{measured_half_ppm, TOF_PPM};
use mzlab_core::{mzidx, upload};

const IONS: [f64; 6] = [150.05, 210.11, 280.16, 350.22, 420.27, 505.31];

/// Forty scans of six ions eluting together. Each ion moves by a fixed pattern of `jitter` ppm, and has a brighter or fainter `neighbour` at a
/// fixed distance in ppm when one is given.
fn run(
    jitter: f64,
    neighbour: Option<f64>,
    scans: usize,
    tof: bool,
    both_polarities: bool,
) -> Option<f64> {
    let mut head = Header::default();
    if tof {
        head.components = vec![(
            "analyzer".into(),
            "MS:1000084".into(),
            "time-of-flight".into(),
        )];
    }
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    let total = if both_polarities { 2 * scans } else { scans };
    w.open_spectra(total).unwrap();
    for n in 0..total {
        let negative = both_polarities && n % 2 == 1;
        let k = if both_polarities { n / 2 } else { n };
        let shape = (-((k as f64 - scans as f64 / 2.0) / (scans as f64 / 6.0)).powi(2)).exp();
        let (mut mz, mut intensity) = (Vec::new(), Vec::new());
        for (i, &c) in IONS.iter().enumerate() {
            // -1, -0.5, 0, 0.5, 1 in a mixed order
            let step = ((k * 7 + i) % 5) as f64 / 2.0 - 1.0;
            mz.push(if negative { c + 0.4 } else { c } * (1.0 + step * jitter * 1e-6));
            intensity.push((1e5 * (i + 1) as f64 * shape) as f32 + 1.0);
            if let Some(d) = neighbour {
                mz.push(c * (1.0 + d * 1e-6));
                intensity.push((3e4 * (i + 1) as f64 * shape) as f32 + 1.0);
            }
        }
        w.spectrum(&Spectrum {
            index: n,
            id: format!("scan={}", n + 1),
            level: 1,
            rt: k as f64 / 10.0,
            polarity: if negative { -1 } else { 1 },
            profile: false,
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
fn the_window_follows_the_scatter() {
    for jitter in [12.0, 20.0] {
        let w = run(jitter, None, 40, true, false).unwrap();
        assert!(
            (jitter * 0.9..=jitter + 1.0).contains(&w),
            "{w} for {jitter}"
        );
    }
    assert_eq!(run(1.0, None, 40, true, false), Some(5.0));
}

#[test]
fn the_window_stops_at_thirty() {
    assert_eq!(run(45.0, None, 40, true, false), Some(30.0));
}

#[test]
fn a_close_ion_does_not_widen_it() {
    for d in [25.0, 40.0, -40.0] {
        assert_eq!(run(2.0, Some(d), 40, true, false), Some(5.0), "{d}");
    }
}

#[test]
fn the_two_polarities_are_not_mixed() {
    assert_eq!(run(1.0, None, 40, true, true), Some(5.0));
}

#[test]
fn a_run_too_short_to_measure_has_the_rule_of_its_instrument() {
    assert_eq!(run(20.0, None, 3, true, false), Some(TOF_PPM));
    assert_eq!(run(20.0, None, 3, false, false), None);
}
