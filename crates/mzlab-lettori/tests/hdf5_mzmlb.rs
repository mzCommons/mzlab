//! The module `aperti` reads mzMLb (docs/agenti/readers-hdf5.md). The files in `tests/data/hdf5` come from h5py (`tests/hdf5_fixtures.py`, values by formula): chunked with
//! deflate + shuffle + Fletcher-32 (and zstd chunks, filter 32015), contiguous, big-endian and with hundreds of chunks (a B-tree of two levels). The official PSI sample runs when `MZLAB_DATI` is set.
#![cfg(feature = "hdf5")]

mod common;
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

use common::{file_set, written_mzml};
use mzlab_core::error::Result;
use mzlab_core::readers::{Limits, Reader};

const CHUNKED: &[u8] = include_bytes!("data/hdf5/synth.mzMLb");
const CONTIGUOUS: &[u8] = include_bytes!("data/hdf5/synth_contiguous.mzMLb");
const BIG_ENDIAN: &[u8] = include_bytes!("data/hdf5/synth_bigendian.mzMLb");
const MANY: &[u8] = include_bytes!("data/hdf5/synth_many_chunks.mzMLb");
const ZSTD: &[u8] = include_bytes!("data/hdf5/synth_zstd.mzMLb");
const NOT_MZMLB: &[u8] = include_bytes!("data/hdf5/not_mzmlb.h5");

fn open(name: &str, b: &[u8]) -> Result<Box<dyn Reader>> {
    mzlab_lettori::open(file_set(name, b.to_vec()), &Limits::sito())
}

/// The values the generator writes: m/z `100 + 10 k + 0.25 i`, intensity `1000 + k + i`.
fn expect(k: usize, n: usize) -> (Vec<f64>, Vec<f32>) {
    (
        (0..n)
            .map(|i| 100.0 + 10.0 * k as f64 + 0.25 * i as f64)
            .collect(),
        (0..n).map(|i| (1000 + k + i) as f32).collect(),
    )
}

#[test]
fn every_layout_reads_the_same_spectra() {
    for (name, file, counts) in [
        ("chunked", CHUNKED, vec![5, 3, 8]),
        ("contiguous", CONTIGUOUS, vec![5, 3, 8]),
        ("big endian", BIG_ENDIAN, vec![5, 3, 8]),
        ("many chunks", MANY, vec![3000, 2, 5]),
        ("zstd chunks", ZSTD, vec![5, 3, 8]),
    ] {
        let mut l = open("run.mzMLb", file).unwrap_or_else(|e| panic!("{name}: {}", e.key));
        assert_eq!(l.samples()[0].scansioni, counts.len(), "{name}");
        for (k, &n) in counts.iter().enumerate() {
            let s = l.scan(0, k).unwrap();
            let (mz, it) = expect(k, n);
            assert_eq!((s.mz, s.intensity), (mz, it), "{name} scan {k}");
            assert_eq!(
                (s.level, s.polarity, s.id.as_str()),
                (1, 1, format!("scan={}", k + 1).as_str()),
                "{name}"
            );
            assert!((s.rt - 0.5 * (k + 1) as f64).abs() < 1e-9, "{name}");
        }
    }
}

#[test]
fn the_chromatogram_comes_from_its_datasets() {
    let mut l = open("run.mzMLb", CHUNKED).unwrap();
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.time, [0.5, 1.0, 1.5, 2.0, 2.5, 3.0]);
    assert_eq!(tic.intensity, [100.0f64, 200.0, 300.0, 400.0, 500.0, 600.0]);
}

#[test]
fn the_mzml_written_is_indexed_and_has_the_arrays() {
    let mut l = open("run.mzMLb", CHUNKED).unwrap();
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(out.matches("<spectrum ").count() == 3);
    assert!(
        !out.contains("MS:1002841"),
        "the external references do not travel"
    );
}

#[test]
fn the_name_is_not_enough_the_content_counts() {
    let e = open("run.mzMLb", b"not an hdf5 file at all").err().unwrap();
    assert_eq!(e.key, "err.file.notAccepted");
    let e = open("other.mzMLb", NOT_MZMLB).err().unwrap();
    assert_eq!(e.key, "err.file.notThisFormat");
    assert!(
        e.params.iter().any(|(k, v)| *k == "ext" && v == "mzMLb"),
        "{e:?}"
    );
    // the same bytes under another name are not read as mzMLb
    assert!(open("run.bin", CHUNKED).is_err());
}

/// A file cut anywhere, or with bytes changed, is an error or a read, never a panic or a huge allocation.
#[test]
fn damaged_files_never_panic() {
    let mut cuts = 0;
    for n in (0..CHUNKED.len()).step_by(97) {
        if let Ok(mut l) = open("run.mzMLb", &CHUNKED[..n]) {
            let _ = (0..3).map(|k| l.scan(0, k)).count();
        }
        cuts += 1;
    }
    assert!(cuts > 100);
    let mut seed = 0x9e3779b97f4a7c15u64;
    // MZLAB_HDF5_FUZZ_ROUNDS raises the number of rounds for a long local run
    let rounds = std::env::var("MZLAB_HDF5_FUZZ_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    for r in 0..rounds {
        let mut b = [CHUNKED, MANY, CONTIGUOUS][r % 3].to_vec();
        for _ in 0..4 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let at = (seed >> 33) as usize % b.len();
            b[at] ^= (seed >> 20) as u8 | 1;
        }
        if let Ok(mut l) = open("run.mzMLb", &b) {
            for k in 0..l.samples()[0].scansioni.min(4) {
                let _ = l.scan(0, k);
            }
            let _ = l.chromatogram(0, "TIC");
        }
    }
}

#[test]
fn a_tight_budget_is_refused_not_allocated() {
    let tight = Limits {
        byte: 1 << 10,
        ..Limits::sito()
    };
    let e = mzlab_lettori::open(file_set("run.mzMLb", MANY.to_vec()), &tight).err();
    assert!(e.is_some(), "the 20 KB XML does not fit in 1 KB");
}

/// The official PSI sample `tiny.pwiz.1.1.mzMLb` is the same run as `tiny.pwiz.1.1.mzML`: every scan and chromatogram must read the same (needs the private data repository).
#[test]
fn the_official_sample_reads_as_its_mzml() {
    let Some(dir) = dati_percorsi::path("dati/formati/aperti/mzML_ufficiali_psi/esempi_mzML_1_1")
    else {
        eprintln!("SKIP the official mzMLb sample: no data repository (MZLAB_DATI)");
        return;
    };
    let (Ok(b), Ok(x)) = (
        std::fs::read(dir.join("tiny.pwiz.1.1.mzMLb")),
        std::fs::read(dir.join("tiny.pwiz.1.1.mzML")),
    ) else {
        eprintln!("SKIP the official mzMLb sample: file not in the data repository");
        return;
    };
    let mut hdf = open("tiny.pwiz.1.1.mzMLb", &b).unwrap();
    let xml = mzlab_core::mzml::read(&x[..]).unwrap();
    let n = xml.spectra.len();
    assert_eq!(hdf.samples()[0].scansioni, n);
    for k in 0..n {
        let (h, m) = (hdf.scan(0, k).unwrap(), xml.spectra[k].clone());
        assert_eq!(
            (h.mz, h.intensity, h.level, h.id),
            (m.mz, m.intensity, m.level, m.id),
            "scan {k}"
        );
        assert_eq!(h.rt, m.rt);
        assert_eq!(h.precursor, m.precursor);
    }
    for m in &xml.chromatograms {
        let h = hdf.chromatogram(0, &m.id).unwrap();
        assert_eq!(
            (h.time, h.intensity),
            (m.time.clone(), m.intensity.clone()),
            "chromatogram {}",
            m.id
        );
    }
}
