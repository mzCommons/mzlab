use mzlab_core::idxread::Index;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use super::*;

/// Invented: one ion at 500 m/z, one point per scan, (offset in ppm, intensity).
fn file(points: &[(f64, f32)]) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(points.len()).unwrap();
    for (s, &(ppm, y)) in points.iter().enumerate() {
        w.spectrum(&Spectrum {
            index: s,
            id: format!("scan={}", s + 1),
            level: 1,
            rt: s as f64 * 0.01,
            polarity: 1,
            filter: "TOFMS + c ESI Full ms [100.0000-1000.0000]".into(),
            mz: vec![500.0 * (1.0 + ppm * 1e-6)],
            intensity: vec![y],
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

/// The top sits 20 ppm away from the tail (scans 4 to 6).
const CUT: [(f64, f32); 7] = [
    (0.0, 2e3),
    (20.0, 8e4),
    (21.0, 9e4),
    (20.0, 7e4),
    (0.0, 3e4),
    (0.0, 1e4),
    (0.0, 2e3),
];

/// Rows as (scan_lo, scan_hi, apex, height, ppm), and the `REASON_TOP` of each after `mark`.
fn marked(points: &[(f64, f32)], rows: &[(u32, u32, u32, f32, f64)]) -> Vec<bool> {
    let mut f = FileFeatures::default();
    for &(lo, hi, apex, height, ppm) in rows {
        f.mz.push(500.0 * (1.0 + ppm * 1e-6));
        f.scan_lo.push(lo);
        f.scan_hi.push(hi);
        f.apex.push(apex);
        f.height.push(height);
        f.qreason.push(0);
    }
    let p = Params {
        min_height: 500.0,
        ..Params::default()
    };
    mark(&mut file(points), &mut f, &p).unwrap();
    f.qreason.iter().map(|q| q & REASON_TOP != 0).collect()
}

#[test]
fn a_tail_without_its_top_is_marked() {
    assert_eq!(marked(&CUT, &[(4, 6, 4, 3e4, 0.0)]), [true]);
}

#[test]
fn a_whole_peak_and_a_top_held_by_another_row_are_not() {
    assert_eq!(marked(&CUT, &[(0, 6, 2, 9e4, 20.0)]), [false]);
    // the signal before the second row is the first row's own
    let rows = [(0, 3, 2, 9e4, 20.0), (4, 6, 4, 3e4, 0.0)];
    assert_eq!(marked(&CUT, &rows), [false, false]);
}

#[test]
fn a_weak_row_is_not_marked() {
    assert_eq!(marked(&CUT, &[(4, 6, 4, 2e3, 0.0)]), [false]);
}
