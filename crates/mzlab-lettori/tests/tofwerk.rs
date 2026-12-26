//! The reader of TofDaq `.h5` files (docs/agenti/tofwerk.md) on runs written by h5py (`tests/hdf5_fixtures.py`, invented numbers): one stopped inside a write, one with segments,
//! one whose segments add up many blocks, one with only the sum of its spectra and one with only the areas of its peaks.
#![cfg(feature = "hdf5")]

#[path = "shared/reader_text.rs"]
mod reader_text;

use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

const RUN: &[u8] = include_bytes!("data/hdf5/synth.h5");
const SEGMENTS: &[u8] = include_bytes!("data/hdf5/synth_segments.h5");
const BLOCKS: &[u8] = include_bytes!("data/hdf5/synth_blocks.h5");
const SUM: &[u8] = include_bytes!("data/hdf5/synth_sum.h5");
const AREAS: &[u8] = include_bytes!("data/hdf5/synth_areas.h5");

fn read(b: &[u8]) -> Result<Box<dyn Reader>> {
    let fs = FileSet {
        members: vec![Member {
            name: "lab/run.h5".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito())
}

fn open(b: &[u8]) -> Box<dyn Reader> {
    read(b).unwrap()
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| (a - b).abs() <= 1e-6 * b.abs())
}

/// The m/z of a sample with the numbers of the generator.
fn mz(sample: u32) -> f64 {
    ((f64::from(sample) + 50.0) / 100.0).powi(2)
}

#[test]
fn a_buffer_is_one_spectrum_and_those_never_measured_are_left_out() {
    let mut l = open(RUN);
    assert_eq!(l.format().id(), "tofwerk-h5");
    let ix = l.index(0).unwrap().to_vec();
    // two writes of three buffers, stopped after two of the second
    let times: Vec<f64> = ix.iter().map(|e| e.rt).collect();
    assert!(near(&times, &[0.0, 0.01, 0.02, 0.03, 0.04]), "{times:?}");
    let tics: Vec<f64> = ix.iter().map(|e| e.tic).collect();
    assert_eq!(tics, [17.5, 28.5, 39.5, 50.5, 61.5]);
    assert_eq!(
        (ix[4].id.as_str(), ix[4].livello, ix[4].polarita),
        ("scan=5", 1, 1)
    );
    let s = l.scan(0, 1).unwrap();
    assert!(s.profile);
    assert_eq!(s.intensity, [0.0, 2.0, 20.0, 2.5, 0.0, 0.0, 4.0, 0.0]);
    assert!(near(
        &s.mz,
        &[99, 100, 101, 102, 103, 349, 350, 351].map(mz)
    ));
    assert!(l.scan(0, 5).is_err() && l.index(1).is_err());
    let place: Vec<String> = l
        .scan_header(0, 4)
        .unwrap()
        .into_iter()
        .map(|f| format!("{} {}", f.name, f.valore))
        .collect();
    assert_eq!(place, ["write 2", "buffer 2"]);
}

#[test]
fn the_peaks_of_the_table_are_traces() {
    let mut l = open(RUN);
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(
        ids,
        [
            "TIC",
            "BPC",
            "peak [A]+ m/z 2.2800",
            "peak [B]+ m/z 16.0000"
        ]
    );
    let c = l.chromatogram(0, &ids[2]).unwrap();
    assert!(near(
        &c.intensity,
        &[0.0135, 0.0245, 0.0355, 0.0465, 0.0575]
    ));
    assert_eq!(
        (c.index, c.unit.as_str(), c.time.len()),
        (2, "ions per extraction", 5)
    );
    assert_eq!(
        l.chromatogram(0, "BPC").unwrap().intensity,
        [10.0, 20.0, 30.0, 40.0, 50.0]
    );
    assert!(l.chromatogram(0, "peak").is_err());
}

#[test]
fn a_segment_is_a_spectrum_at_its_own_time() {
    let mut l = open(SEGMENTS);
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 12);
    // 1000 extractions of 50 microseconds
    assert!((ix[5].rt * 60.0 - 0.65).abs() < 1e-9, "{}", ix[5].rt);
    let s = l.scan(0, 5).unwrap();
    assert_eq!(s.intensity, [0.0, 2.0, 21.0, 2.5, 0.0, 0.0, 8.0, 0.0]);
    let c = l.chromatogram(0, "peak [B]+ m/z 16.0000").unwrap();
    assert!(near(
        &c.intensity[..5],
        &[0.004, 0.008, 0.012, 0.016, 0.004]
    ));
}

#[test]
fn the_segments_of_many_blocks_are_added_and_unknown_laws_take_the_listed_masses() {
    let mut l = open(BLOCKS);
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!((ix.len(), ix[0].polarita), (3, -1));
    let s = l.scan(0, 0).unwrap();
    assert_eq!(s.intensity, [0.0, 4.0, 46.0, 10.0, 0.0, 0.0, 40.0, 0.0]);
    assert!(near(&s.mz[..3], &[10.9, 11.0, 11.1]), "{:?}", s.mz);
    let c = l.chromatogram(0, "peak [B]+ m/z 16.0000").unwrap();
    assert!(near(&c.intensity, &[0.04; 3]));
}

#[test]
fn a_run_without_its_spectra_gives_what_it_has() {
    let mut l = open(SUM);
    assert_eq!(l.index(0).unwrap().len(), 1);
    let s = l.scan(0, 0).unwrap();
    assert_eq!(s.intensity, [0.0, 6.0, 60.0, 7.5, 0.0, 0.0, 12.0, 0.0]);
    let ids = l.chromatograms(0).unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(l.chromatogram(0, &ids[1].id).unwrap().time.len(), 3);

    let mut l = open(AREAS);
    assert!(l.index(0).unwrap().is_empty());
    let c = l.chromatogram(0, "peak [A]+ m/z 2.2800").unwrap();
    assert_eq!(c.time.len(), 24);
    assert!((c.time[23] * 60.0 - 3.15).abs() < 1e-9);
    let x = mzml(&mut *l);
    assert_eq!(x.matches("<chromatogram ").count(), 2);
}

#[test]
fn the_document_of_the_run_leaves_the_configuration_out() {
    let mut l = open(RUN);
    let d = l.method(0).unwrap();
    assert!(d.contains("2015-01-02T03:04:05Z"), "{d}");
    assert!(d.contains("TofDaq 1.500") && d.contains("MassCalibration p1"));
    assert!(!d.contains("xxxx"));
    let x = mzml(&mut *l);
    assert!(x.contains("scan number only nativeID format"));
    assert_eq!(x.matches("<spectrum ").count(), 5);
}

#[test]
fn hdf5_of_another_program_and_cut_files_are_refused() {
    let other = include_bytes!("data/hdf5/not_mzmlb.h5");
    assert_eq!(read(other).err().unwrap().key, "err.file.notAccepted");
    assert_eq!(
        read(&RUN[..3000]).err().unwrap().key,
        "err.file.tofwerkDamaged"
    );
    assert_eq!(read(b"text").err().unwrap().key, "err.file.notThisFormat");
}

/// A changed byte gives the same numbers, a refusal or a spectrum said to be damaged: the packed blocks have a checksum of their own.
#[test]
fn a_damaged_block_loses_its_spectra_alone() {
    let mut b = RUN.to_vec();
    // the first packed block of TofData
    let at = (0..b.len() - 2)
        .find(|&i| b[i] == 0x78 && matches!(b[i + 1], 0x5e | 0x9c))
        .unwrap();
    b[at + 4] ^= 0x55;
    b[at + 5] ^= 0x55;
    let mut l = open(&b);
    let n = l.index(0).unwrap().len();
    let read = (0..n).filter(|&k| l.scan(0, k).is_ok()).count();
    assert!(n == 5 && (3..5).contains(&read), "{read} of {n}");
}
