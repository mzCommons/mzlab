//! The traces of the LC modules of an Agilent `.D` (`AcqData/<module>.cd` and `.cg`) are chromatograms after those of the scans: times from the first time and the step of the file,
//! a pressure in pascal. A cut pair is told and the run read; a descriptor laid out in another way stays among the files not decoded. Invented values.

#![allow(clippy::disallowed_methods)]

mod agilent_synth;

use agilent_synth::{encode, sample};
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};

/// (channel, name, unit, first time, step, values)
type Signal = (&'static str, &'static str, &'static str, f64, f64, Vec<f64>);

fn pair(version: u32, signals: &[Signal]) -> (Vec<u8>, Vec<u8>) {
    let (mut cd, mut cg) = (vec![0u8; 68], vec![0u8; 68]);
    let ints = |b: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    let text = |b: &mut Vec<u8>, t: &str| {
        b.push(t.len() as u8);
        b.extend(t.as_bytes());
    };
    ints(&mut cd, &[version, 1012, signals.len() as u32]);
    for (channel, name, unit, first, step, y) in signals {
        text(&mut cd, channel);
        text(&mut cd, name);
        ints(&mut cd, &[2]);
        cd.extend((cg.len() as u64).to_le_bytes());
        ints(&mut cd, &[y.len() as u32, 1, 2, 1, 2]);
        cd.extend(1f64.to_le_bytes());
        ints(&mut cd, &[6, 3, 2, 0]);
        text(&mut cd, unit);
        cd.extend(1f64.to_le_bytes());
        ints(&mut cd, &[6, 2]);
        [first, step]
            .into_iter()
            .chain(y)
            .for_each(|v| cg.extend(v.to_le_bytes()));
    }
    (cd, cg)
}

fn pump() -> Vec<Signal> {
    vec![
        ("A", " Pressure", "bar", 0.25, 0.5, vec![100.0, 101.5, 99.0]),
        ("B", " Flow", "mL/min", 0.0, 1.0, vec![0.3, 0.4]),
    ]
}

fn open(files: &[(&str, &[u8])]) -> Box<dyn Reader> {
    let (scan, peak) = encode(&sample());
    let mut all = vec![("MSScan.bin", scan), ("MSPeak.bin", peak)];
    all.extend(files.iter().map(|(n, b)| (*n, b.to_vec())));
    let members = all
        .into_iter()
        .map(|(n, b)| Member {
            name: format!("x.D/AcqData/{n}"),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        })
        .collect();
    readers::open(FileSet { members }, &Limits::sito()).expect("the run opens")
}

/// The traces the read counts as damaged, and its cause; every scan is read.
fn damaged(l: &mut dyn Reader) -> (usize, &'static str) {
    let lost = l.losses(0).unwrap();
    assert_eq!(lost.lost(), 0);
    (lost.traces, lost.cause)
}

#[test]
fn the_traces_of_the_modules_follow_those_of_the_scans() {
    let (cd, cg) = pair(1, &pump());
    let (oven_cd, oven_cg) = pair(
        1,
        &[("A", "Left Temperature", "°C", 0.0, 0.1, vec![40.0; 4])],
    );
    let (dad_cd, dad_cg) = pair(
        1,
        &[(
            "A",
            "Sig=254.0,4.0  Ref=off",
            "mAU",
            0.0,
            0.2,
            vec![1.0, 7.0],
        )],
    );
    let mut l = open(&[
        ("TCC1.cd", &oven_cd),
        ("TCC1.cg", &oven_cg),
        ("BinPump1.cd", &cd),
        ("BinPump1.cg", &cg),
        ("DAD1.cd", &dad_cd),
        ("DAD1.cg", &dad_cg),
    ]);
    let all = l.chromatograms(0).unwrap();
    let tail: Vec<_> = (all[all.len() - 4..].iter())
        .map(|c| (c.id.as_str(), c.tipo, c.unita.as_str()))
        .collect();
    assert_eq!(
        tail,
        [
            ("BinPump1 A: Pressure", ChromKind::Pressure, "pascal"),
            ("BinPump1 B: Flow", ChromKind::Analog, "mL/min"),
            ("DAD1 A: Sig=254.0,4.0  Ref=off", ChromKind::Pda, "mAU"),
            ("TCC1 A: Left Temperature", ChromKind::Analog, "°C"),
        ]
    );
    let p = l.chromatogram(0, "BinPump1 A: Pressure").unwrap();
    assert_eq!(p.time, [0.25, 0.75, 1.25]);
    assert_eq!(p.intensity, [1.0e7, 1.015e7, 9.9e6]);
    assert_eq!(p.index, all.len() - 4);
    assert_eq!(damaged(&mut *l), (0, ""));
    let doc = l.method(0).unwrap();
    for f in ["BinPump1", "TCC1", "DAD1"] {
        assert!(!doc.contains(&format!("\"place\":\"AcqData/{f}")), "{doc}");
    }
}

#[test]
fn a_cut_pair_is_told_and_what_is_there_is_read() {
    let (cd, cg) = pair(1, &pump());
    let mut l = open(&[("BinPump1.cd", &cd), ("BinPump1.cg", &cg[..cg.len() - 28])]);
    assert_eq!(
        l.chromatogram(0, "BinPump1 A: Pressure")
            .unwrap()
            .time
            .len(),
        3
    );
    assert!(
        (l.chromatograms(0).unwrap().iter()).all(|c| c.id != "BinPump1 B: Flow"),
        "a trace without a point is not listed"
    );
    assert_eq!(damaged(&mut *l), (1, "warn.file.damaged"));
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("AcqData/BinPump1.cg: 3 of 5 points of its traces read"),
        "{doc}"
    );
}

/// Junk in a `.cg` that is a number only until it is turned into pascal: the point is left out and told, the run and its other traces are read.
#[test]
fn a_damaged_point_of_a_trace_does_not_refuse_the_run() {
    let mut signals = pump();
    signals[0].5[1] = 1.0e305;
    signals[1].5[0] = f64::NAN;
    let (cd, cg) = pair(1, &signals);
    let mut l = open(&[("BinPump1.cd", &cd), ("BinPump1.cg", &cg)]);
    let p = l.chromatogram(0, "BinPump1 A: Pressure").unwrap();
    assert_eq!(
        (p.time, p.intensity),
        (vec![0.25, 1.25], vec![1.0e7, 9.9e6])
    );
    let f = l.chromatogram(0, "BinPump1 B: Flow").unwrap();
    assert_eq!((f.time, f.intensity), (vec![1.0], vec![0.4]));
    assert_eq!(damaged(&mut *l), (2, "warn.file.damaged"));
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("AcqData/BinPump1.cg: 3 of 5 points of its traces read"),
        "{doc}"
    );
}

#[test]
fn a_pair_that_is_not_understood_stays_among_the_files_not_decoded() {
    let (cd, cg) = pair(2, &pump());
    let (whole, _) = pair(1, &pump());
    for files in [
        vec![("BinPump1.cd", cd.as_slice()), ("BinPump1.cg", &cg)],
        vec![
            ("BinPump1.cd", &whole[..whole.len() - 1]),
            ("BinPump1.cg", &cg),
        ],
        vec![("BinPump1.cd", whole.as_slice())],
    ] {
        let mut l = open(&files);
        assert!((l.chromatograms(0).unwrap().iter()).all(|c| !c.id.starts_with("BinPump1")));
        let doc = l.method(0).unwrap();
        assert!(
            doc.contains("meta.notDecoded") && doc.contains("BinPump1.cd"),
            "{doc}"
        );
    }
}

/// A browser lists a folder in the order of the disk and the CLI by name: the header of the mzML must not depend on it.
#[test]
fn the_order_of_the_files_does_not_change_the_header() {
    let (cd, cg) = pair(1, &pump());
    let files: [(&str, &[u8]); 4] = [
        ("BinPump1.cd", &cd),
        ("BinPump1.cg", &cg),
        ("MSActualDefs.xml", b"<a/>"),
        ("Worklist.xml", b"<w/>"),
    ];
    let mut mixed = files;
    mixed.reverse();
    let sources = |f: &[(&str, &[u8])]| {
        let h = open(f).mzml_header(0).unwrap().expect("a header");
        (h.sources, h.source_sha1)
    };
    let (names, hashes) = sources(&files);
    assert!(names.iter().any(|n| n.ends_with("BinPump1.cg")));
    assert_eq!((names, hashes), sources(&mixed));
}
