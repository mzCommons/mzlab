#![cfg(feature = "thermo")]
//! An LCQ run with its surveys in profile and its MS2 in centroids (`mzlab_rawsynth::set`, `lcq_v62.raw`): both kinds open with their points, a
//! damaged profile loses its own scan only. Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn run() -> Vec<u8> {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    files.find(|f| f.name == "lcq_v62.raw").unwrap().bytes
}

fn open(bytes: Vec<u8>) -> Box<dyn Reader> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito()).unwrap()
}

#[test]
fn the_surveys_are_profiles_and_the_ms2_are_peaks() {
    let mut l = open(run());
    let modes: Vec<bool> = (0..6).map(|k| l.scan(0, k).unwrap().profile).collect();
    assert_eq!(modes, [true, false].repeat(3));
    let s = l.scan(0, 2).unwrap();
    assert_eq!((s.mz.len(), s.mz[0], s.mz[160]), (161, 150.0, 160.0));
    assert_eq!(
        s.intensity[38..43],
        [1400.0, 1700.0, 2000.0, 1700.0, 1400.0]
    );
    assert_eq!(s.mz[40], 152.5);
    let s = l.scan(0, 3).unwrap();
    assert_eq!(s.mz, [120.25, 201.5, 350.125]);
    assert_eq!(s.intensity, [40.0, 2300.0, 7.0]);
}

#[test]
fn a_damaged_profile_loses_its_own_scan_only() {
    let mut b = run();
    // the segment record of the second survey: its step
    let at: Vec<usize> = b
        .windows(8)
        .enumerate()
        .filter(|(_, w)| *w == 0.0625f64.to_le_bytes())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 3);
    b[at[1]..at[1] + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    let mut l = open(b);
    let points: Vec<usize> = (0..6)
        .map(|k| l.scan(0, k).map_or(0, |s| s.mz.len()))
        .collect();
    assert_eq!(points, [161, 3, 0, 3, 161, 3]);
}
