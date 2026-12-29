//! MS2 peaks whose values are exact 32-bit numbers are stored in 32 bits (version 7) and read back as the 64-bit values of the mzML, bit for bit, also by
//! a section that shares them; a value that is not one keeps its array in 64 bits. Synthetic data only.

#![allow(clippy::cast_possible_truncation)] // small test values

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;

const SCANS: usize = 200;
const POINTS: usize = 500;

/// Scan `i`: m/z in steps of a quarter, plus `off` (0.1 makes them no 32-bit number); the polarities alternate.
fn peaks(i: usize, off: f64) -> (Vec<f64>, Vec<f32>) {
    let mz = (0..POINTS).map(|j| 100.0 + j as f64 + ((i + j) % 4) as f64 * 0.25 + off);
    let it = (0..POINTS).map(|j| (1 + (i * 7 + j) % 900) as f32);
    (mz.collect(), it.collect())
}

fn index(off: f64) -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "narrow".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(SCANS).unwrap();
    for i in 0..SCANS {
        let (mz, intensity) = peaks(i, off);
        w.spectrum(&Spectrum {
            index: i,
            id: format!("controllerType=0 controllerNumber=1 scan={}", i + 1),
            level: 2,
            rt: 0.05 * i as f64,
            polarity: if i % 2 == 0 { 1 } else { -1 },
            profile: false,
            filter: String::new(),
            precursor: None,
            mz,
            intensity,
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "narrow.mzML").unwrap();
    build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0
}

/// Every peak of a section as `(place of the scan, m/z bits, intensity bits)`, in order.
fn read(idx: &mut Index<Vec<u8>>, key: Option<i8>) -> Vec<(usize, u64, u64)> {
    let si = idx.section_of(2, key).unwrap();
    let mut got = Vec::new();
    let n = idx.sections[si].n_peaks;
    idx.each_peak(si, 0, n, |p, mz, it| {
        got.push((p, mz.to_bits(), it.to_bits()))
    })
    .unwrap();
    got
}

fn wanted(off: f64, parity: Option<usize>) -> Vec<(usize, u64, u64)> {
    let scans = (0..SCANS).filter(|i| parity.is_none_or(|p| i % 2 == p));
    let mut all: Vec<(usize, f64, f64)> = Vec::new();
    for (place, i) in scans.enumerate() {
        let (mz, it) = peaks(i, off);
        all.extend(
            mz.into_iter()
                .zip(it)
                .map(|(m, y)| (place, m, f64::from(y))),
        );
    }
    // stable: equal m/z stay in the order of the scans
    #[allow(clippy::disallowed_methods)] // a test builds what it expects
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all.into_iter()
        .map(|(p, m, y)| (p, m.to_bits(), y.to_bits()))
        .collect()
}

#[test]
fn narrowed_arrays_read_as_the_64_bit_ones() {
    // m/z and intensities narrowed (12 B a peak), then intensities only (16 B)
    let mut sizes = Vec::new();
    for off in [0.0, 0.1] {
        let file = index(off);
        assert_eq!(file[8..12], 7u32.to_le_bytes());
        sizes.push(file.len());
        let len = file.len() as u64;
        let mut idx = Index::open(file, len).unwrap();
        for (pol, parity) in [(None, None), (Some(1), Some(0)), (Some(-1), Some(1))] {
            assert_eq!(read(&mut idx, pol), wanted(off, parity), "{off} {pol:?}");
        }
    }
    let grown = sizes[1] - sizes[0];
    assert!(grown.abs_diff(4 * SCANS * POINTS) < 1024, "{grown}");
}
