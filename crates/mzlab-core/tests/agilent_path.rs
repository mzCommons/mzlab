//! One reader for an Agilent `.D`: the CLI, the app and the `agilent` module of the site read it with the same code (`crates/mzlab-core/src/agilent/`), whatever
//! features the build has. A run of QqQ MRM visits (ScanType 256) reads as SRM chromatograms, a folder without `MSPeak.bin` from its profile file. Synthetic
//! folders only.

#![allow(clippy::disallowed_methods)]

mod agilent_synth;

use agilent_synth::{encode, sample};
use mzlab_core::readers::{self, FileSet, Limits, Member};

fn open(scan: Vec<u8>, peak: Vec<u8>) -> mzlab_core::error::Result<Box<dyn readers::Reader>> {
    open_with(scan, "MSPeak.bin", peak)
}

/// The run with its points in `AcqData/<punti>` (`MSPeak.bin`, or `MSProfile.bin` of a folder without peaks).
fn open_with(
    scan: Vec<u8>,
    points: &str,
    peak: Vec<u8>,
) -> mzlab_core::error::Result<Box<dyn readers::Reader>> {
    let members = [
        ("x.D/AcqData/MSScan.bin".to_string(), scan),
        (format!("x.D/AcqData/{points}"), peak),
    ]
    .into_iter()
    .map(|(n, b)| Member {
        name: n,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    })
    .collect();
    readers::open(FileSet { members }, &Limits::sito())
}

/// A GC/MS run whose scans after the first are MRM visits.
fn mrm() -> (Vec<u8>, Vec<u8>) {
    let mut s = sample();
    for x in s.iter_mut().skip(1) {
        x.kind = 256;
        x.level = 2;
    }
    encode(&s)
}

#[test]
fn mrm_visits_read_as_srm_chromatograms() {
    let (scan, peak) = mrm();
    let mut l = open(scan, peak).expect("opens");
    assert_eq!(l.samples()[0].scansioni, 1);
    let srm = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .filter(|c| c.id.starts_with("SRM SIC "))
        .count();
    assert_eq!(srm, 3);
}

/// The scans and the TIC of a plain GC/MS run, as text: every build must give the same, so all compare it with one pinned value.
fn reading(l: &mut Box<dyn readers::Reader>) -> String {
    let ix = l.index(0).unwrap().to_vec();
    let mut out = String::new();
    for (j, v) in ix.iter().enumerate() {
        let s = l.scan(0, j).unwrap();
        let i: Vec<f64> = (0..s.mz.len()).map(|k| s.intensity_f64(k)).collect();
        out += &format!("{} {:?} {:?} {:?}\n", v.id, v.rt, s.mz, i);
    }
    let tic = l.chromatogram(0, "TIC").unwrap();
    out + &format!("TIC {:?} {:?}", tic.time, tic.intensity)
}

#[test]
fn a_plain_run_reads_the_same_on_every_build() {
    let (scan, peak) = encode(&sample());
    let mut l = open(scan, peak).expect("opens");
    let got = reading(&mut l);
    eprintln!("LETTURA\n{got}");
    assert_eq!(got, include_str!("agilent_percorso.txt").trim_end());
}

/// A folder with `MSProfile.bin` and no `MSPeak.bin` is read from the profile file, with the same scans and TIC as the plain run.
#[test]
fn a_profile_only_folder_reads_from_the_profile_file() {
    let (scan, peak) = encode(&sample());
    let r = open_with(scan, "MSProfile.bin", peak);
    assert_eq!(
        reading(&mut r.expect("opens")),
        include_str!("agilent_percorso.txt").trim_end()
    );
}
