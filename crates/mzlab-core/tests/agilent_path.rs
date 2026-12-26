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
    open_members(vec![
        ("x.D/AcqData/MSScan.bin".to_string(), scan),
        (format!("x.D/AcqData/{points}"), peak),
    ])
}

fn open_members(
    files: Vec<(String, Vec<u8>)>,
) -> mzlab_core::error::Result<Box<dyn readers::Reader>> {
    let members = files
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

/// A GC triple quadrupole has no `AcqMethod.xml`: its method is in the copy of the method folder.
#[test]
fn the_method_folder_of_a_gc_triple_quadrupole_names_the_transitions() {
    let ids = |files: &[(&str, &str)]| -> Vec<String> {
        let (scan, peak) = mrm();
        let mut all = vec![
            ("x.D/AcqData/MSScan.bin".to_string(), scan),
            ("x.D/AcqData/MSPeak.bin".to_string(), peak),
        ];
        all.extend(
            files
                .iter()
                .map(|(n, b)| (n.to_string(), b.as_bytes().to_vec())),
        );
        let mut l = open_members(all).expect("opens");
        let all = l.chromatograms(0).unwrap().into_iter().map(|c| c.id);
        all.filter(|id| id.starts_with("SRM SIC ")).collect()
    };
    let plain = ids(&[]);
    let masses = |id: &str| -> Vec<String> {
        let words = id.split([' ', '=']).collect::<Vec<_>>();
        vec![words[3].into(), words[5].into()]
    };
    let [q1, q3] = &masses(&plain[0])[..] else {
        panic!("{plain:?}")
    };
    let method = |name: &str| {
        format!("<MSAcqMethod><timeSegments><timeSegment><index>1</index><scanSegments><scanSegment><index>1</index><scanType>MRM</scanType><scanElements><scanElement><compoundName>{name}</compoundName><ms1LowMz>{q1}</ms1LowMz><ms2LowMz>{q3}</ms2LowMz><collisionEnergy>12</collisionEnergy></scanElement></scanElements></scanSegment></scanSegments></timeSegment></timeSegments></MSAcqMethod>")
    };
    let folder = "x.D/AcqData/Run one.M/qqqacqmethod.xml";
    let (gc, lc) = (method("alfa"), method("beta"));
    let named = |v: Vec<String>, name: &str| {
        let end = format!(" name={name}");
        v.iter().filter(|id| id.ends_with(&end)).count()
    };
    assert_eq!(named(ids(&[(folder, &gc)]), "alfa"), 1);
    // the method report of the run comes first
    let both = [(folder, gc.as_str()), ("x.D/AcqData/AcqMethod.xml", &lc)];
    assert_eq!(named(ids(&both), "beta"), 1);
    // a method folder elsewhere is not the one of the run
    let other = [("x.D/Run one.M/qqqacqmethod.xml", gc.as_str())];
    assert_eq!(ids(&other), plain);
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
