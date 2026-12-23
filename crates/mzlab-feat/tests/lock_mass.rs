//! A Waters lock mass written as MS1 takes no part in the features: the file gives what it gives without the reference scans. Invented values.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::table::FileFeatures;
use mzlab_feat::trace::Params;

const SURVEYS: usize = 300;
/// m/z, apex (scan) and height of the ions of the sample.
const IONS: [(f64, f64, f64); 4] = [
    (210.1234, 60.0, 4e5),
    (310.2345, 120.0, 9e5),
    (410.3456, 180.0, 2e5),
    (510.4567, 240.0, 6e5),
];
const REFERENCE: f64 = 455.5555;

fn scan(function: u8, k: usize, rt: f64, peaks: &[(f64, f64)]) -> Spectrum {
    Spectrum {
        id: format!("function={function} process=0 scan={k}"),
        level: 1,
        rt,
        polarity: 1,
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1 as f32).collect(),
        ..Default::default()
    }
}

/// One survey a second and, with `lock`, a reference scan after each twelfth one.
fn index(lock: bool) -> Index<Vec<u8>> {
    let mut scans = Vec::new();
    for k in 0..SURVEYS {
        let peaks: Vec<(f64, f64)> = IONS
            .iter()
            .map(|&(mz, apex, top)| {
                let d = (k as f64 - apex) / 5.0;
                (mz, 50.0 + top * (-0.5 * d * d).exp())
            })
            .collect();
        scans.push(scan(1, k + 1, k as f64 / 60.0, &peaks));
        if lock && k % 12 == 5 {
            let y = 3e5 + 1e4 * (k % 7) as f64;
            let peaks = [(REFERENCE, y), (REFERENCE + 1.0034, 0.2 * y)];
            scans.push(scan(3, k / 12 + 1, (k as f64 + 0.5) / 60.0, &peaks));
        }
    }
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(scans.len()).unwrap();
    for (i, s) in scans.iter_mut().enumerate() {
        s.index = i;
        w.spectrum(s).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "run").unwrap();
    let idx = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0;
    let n = idx.len() as u64;
    Index::open(idx, n).unwrap()
}

fn features(index: &mut Index<Vec<u8>>) -> FileFeatures {
    let p = Params {
        polarity: Some(1),
        ..Params::default()
    };
    analyse(index, &p, &Steps::default()).unwrap().0
}

#[test]
fn the_reference_scans_make_no_feature_and_no_hole() {
    let (mut with, mut without) = (index(true), index(false));
    let found = features(&mut without);
    for (mz, ..) in IONS {
        assert!(found.mz.iter().any(|m| (m - mz).abs() < 0.001), "{mz}");
    }
    assert_eq!(features(&mut with), found);
}

#[test]
fn the_view_counts_the_scans_of_the_sample_alone() {
    let mut x = index(true);
    let all = x.section_of(1, Some(1)).unwrap();
    let own = x.survey_of(Some(1)).unwrap();
    assert_eq!(x.survey_of(Some(1)), Some(own));
    let lock = x.scans.iter().filter(|s| s.is_lock()).count();
    assert!(lock > 12, "{lock}");
    assert_eq!(x.sections[all].n_scans, SURVEYS + lock);
    assert_eq!(x.sections[own].n_scans, SURVEYS);
    let ids = x.arrays(own).unwrap().scan_ids.clone();
    assert_eq!(ids.len(), SURVEYS);
    assert!(ids.iter().all(|&g| !x.scans[g as usize].is_lock()));
    // the reference ion is in the table of the file, not in the view
    let n = x.sections[own].n_peaks;
    let near = |mz: f64| (mz - REFERENCE).abs() < 0.01;
    let (mut seen, mut stored) = (0, 0);
    x.each_peak(own, 0, n, |_, mz, _| seen += usize::from(near(mz)))
        .unwrap();
    x.each_peak(all, 0, n, |_, mz, _| stored += usize::from(near(mz)))
        .unwrap();
    assert_eq!((seen, stored), (0, lock));
    // each peak keeps its scan
    let ion = |v: Vec<f64>| {
        v.iter()
            .position(|y| *y == v.iter().copied().fold(0.0, f64::max))
    };
    let (mz, apex, _) = IONS[1];
    let a = x.search(own, mz - 0.01, false).unwrap();
    let b = x.search(own, mz + 0.01, true).unwrap();
    assert_eq!(ion(x.max_window(own, a, b).unwrap()), Some(apex as usize));
    // a selection of scans of the view, by its places
    let mut lut = vec![u32::MAX; SURVEYS];
    lut[apex as usize] = 0;
    let mut picked = 0;
    x.each_peak_for(own, &lut, |_, _, _| picked += 1).unwrap();
    assert_eq!(picked, IONS.len());
}

#[test]
fn a_file_with_no_lock_mass_reads_its_own_section() {
    let mut x = index(false);
    assert_eq!(x.survey_of(Some(1)), x.section_of(1, Some(1)));
    assert_eq!(
        x.survey_of(Some(-1)).is_some(),
        x.section_of(1, Some(-1)).is_some()
    );
}
