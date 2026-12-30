//! A tall narrow peak of a run with MS1 scans far apart has only three or four points: it is a row, while spikes and low short traces are not.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::trace::{self, Params};

/// Scans of one ion, from the tenth on, over a flat noise background.
const TALL: (f64, [f32; 3]) = (150.0, [3.0e5, 4.0e6, 8.0e5]);
const LOW: (f64, [f32; 3]) = (200.0, [1.0e4, 4.0e4, 1.5e4]);
const SPIKE: (f64, [f32; 1]) = (250.0, [4.0e6]);

/// The `.mzidx` of one centroid file with MS1 scans `cycle` seconds apart.
fn index(cycle: f64) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(60).unwrap();
    for i in 0..60usize {
        let mut peaks: Vec<(f64, f32)> = vec![(400.0 + 0.5 * i as f64, 1.0e3)];
        for (mz, ys) in [(TALL.0, &TALL.1[..]), (LOW.0, &LOW.1), (SPIKE.0, &SPIKE.1)] {
            if let Some(&y) = i.checked_sub(10).and_then(|k| ys.get(k)) {
                peaks.push((mz, y));
            }
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.5 + cycle / 60.0 * i as f64,
            polarity: 1,
            profile: false,
            filter: String::new(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let size = mzml.len() as u64;
    let table = prepare(&mut mzml.clone(), size, "sparse.mzML")
        .unwrap()
        .table;
    build_mzml_to_vec(&table, &mzml, 64 << 20).unwrap().0
}

/// The m/z of the rows of the detection, to the nearest unit.
fn rows(cycle: f64, min_points: u32) -> Vec<i64> {
    let idx = index(cycle);
    let mut open = Index::open(idx.clone(), idx.len() as u64).unwrap();
    let p = Params {
        floor: 2.0e3,
        min_height: 1.6e4,
        min_points,
        ..Params::default()
    };
    let f = trace::detect(&mut open, &p).unwrap();
    f.mz.iter().map(|m| m.round() as i64).collect()
}

#[test]
fn a_tall_peak_of_three_points_is_a_row_only_when_the_scans_are_far_apart() {
    assert_eq!(rows(3.0, trace::MIN_POINTS), [150]);
    assert!(rows(1.0, trace::MIN_POINTS).is_empty());
}

#[test]
fn a_min_points_set_by_the_user_is_kept() {
    assert!(rows(3.0, 4).is_empty());
}
