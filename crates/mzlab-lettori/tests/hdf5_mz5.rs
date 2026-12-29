//! mz5 (ProteoWizard HDF5 layout) through the registry. The official PSI sample runs when `MZLAB_DATI` is set.
#![cfg(feature = "hdf5")]

mod common;
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

use common::file_set;
use mzlab_core::readers::{Limits, Reader};

const DELTAS: &[u8] = include_bytes!("data/hdf5/synth.mz5");
const PLAIN: &[u8] = include_bytes!("data/hdf5/synth_plain.mz5");

fn open(name: &str, b: &[u8]) -> Box<dyn Reader> {
    mzlab_lettori::open(file_set(name, b.to_vec()), &Limits::sito()).unwrap()
}

#[test]
fn m_z_stored_as_differences_come_back_as_values() {
    for (file, counts) in [(DELTAS, vec![5usize, 0, 8]), (PLAIN, vec![5, 3])] {
        let mut r = open("a.mz5", file);
        assert_eq!(r.samples()[0].scansioni, counts.len());
        for (k, n) in counts.iter().enumerate() {
            let s = r.scan(0, k).unwrap();
            let want: Vec<f64> = (0..*n)
                .map(|i| 100.0 + 10.0 * k as f64 + 0.25 * i as f64)
                .collect();
            assert_eq!(s.mz, want, "scan {k}");
            let inten: Vec<f32> = (0..*n).map(|i| (1000 + k + i) as f32).collect();
            assert_eq!(s.intensity.to_vec(), inten, "scan {k}");
            assert_eq!(s.level, 1);
            assert_eq!(s.id, format!("scan={}", k + 1));
        }
    }
}

#[test]
fn the_chromatogram_comes_from_its_datasets() {
    let mut r = open("a.mz5", DELTAS);
    let c = r.chromatogram(0, "tic").unwrap();
    assert_eq!(c.time, (1..=6).map(|i| 0.5 * i as f64).collect::<Vec<_>>());
    assert_eq!(
        c.intensity,
        (1..=6).map(|i| 100.0 * i as f64).collect::<Vec<_>>()
    );
}

#[test]
fn damaged_files_never_panic() {
    for cut in (0..DELTAS.len()).step_by(97) {
        let _ = mzlab_lettori::open(file_set("a.mz5", DELTAS[..cut].to_vec()), &Limits::sito())
            .map(|mut r| {
                for k in 0..3 {
                    let _ = r.scan(0, k);
                }
            });
    }
    let mut seed = 0x9E37_79B9u32;
    for _ in 0..300 {
        let mut b = DELTAS.to_vec();
        for _ in 0..4 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = (seed >> 8) as usize % b.len();
            b[at] ^= (seed & 0xFF) as u8 | 1;
        }
        if let Ok(mut r) = mzlab_lettori::open(file_set("a.mz5", b), &Limits::sito()) {
            for k in 0..3 {
                let _ = r.scan(0, k);
            }
        }
    }
}

#[test]
fn a_file_that_is_not_mz5_is_refused_with_its_format() {
    let e = mzlab_lettori::open(
        file_set("x.mz5", include_bytes!("data/hdf5/not_mzmlb.h5").to_vec()),
        &Limits::sito(),
    )
    .err()
    .unwrap();
    assert_eq!(e.key, "err.file.notThisFormat");
}

#[test]
fn the_official_sample_reads_as_its_mzml() {
    let Some(dir) = dati_percorsi::path("dati/formati/aperti/mzML_ufficiali_psi/esempi_mzML_1_1")
    else {
        eprintln!("SKIP the official mz5 sample: no data repository (MZLAB_DATI)");
        return;
    };
    let (Ok(b), Ok(x)) = (
        std::fs::read(dir.join("tiny.pwiz.1.1.mz5")),
        std::fs::read(dir.join("tiny.pwiz.1.1.mzML")),
    ) else {
        eprintln!("SKIP the official mz5 sample: file not in the data repository");
        return;
    };
    let mut hdf = open("tiny.pwiz.1.1.mz5", &b);
    let xml = mzlab_core::mzml::read(&x[..]).unwrap();
    let n = xml.spectra.len();
    assert_eq!(hdf.samples()[0].scansioni, n);
    for k in 0..n {
        let (h, m) = (hdf.scan(0, k).unwrap(), xml.spectra[k].clone());
        assert_eq!(h.mz, m.mz, "scan {k} m/z");
        assert_eq!(h.intensity, m.intensity, "scan {k} intensity");
        assert_eq!((h.level, h.rt), (m.level, m.rt), "scan {k}");
        assert_eq!(h.precursor, m.precursor, "scan {k} precursor");
    }
    for m in &xml.chromatograms {
        let h = hdf.chromatogram(0, &m.id).unwrap();
        assert_eq!(
            (h.time, h.intensity),
            (m.time.clone(), m.intensity.clone()),
            "{}",
            m.id
        );
    }
}

/// The names of the tables are the last thing of these files: without `FileInformation` nobody knows whether the m/z are differences.
#[test]
fn a_file_that_lost_the_names_of_its_tables_is_refused() {
    let mut b = DELTAS.to_vec();
    let n = b.len();
    b[n - 256..].fill(0);
    let refused = mzlab_lettori::open(file_set("a.mz5", b), &Limits::sito());
    assert!(refused.is_err());
}
