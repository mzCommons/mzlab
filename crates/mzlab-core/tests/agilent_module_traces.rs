//! The traces of the LC modules of an Agilent `.D` (`AcqData/<module>.cd` and `.cg`) are chromatograms after those of the scans: times from the first time and the step of the file,
//! a pressure in pascal. The spectra of the diode array (`DAD1.sd` and `.sp`) are its matrix, with their total as a trace. A cut pair is told and the run read; a descriptor laid out in another way stays among the files not decoded. Invented values.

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

/// The two files of a diode array: a spectrum for each (time, values) at 200, 202... nm.
fn spectra(rows: &[(f64, [f64; 3])]) -> (Vec<u8>, Vec<u8>) {
    let (mut sd, mut sp) = (vec![0u8; 68], vec![0u8; 68]);
    let ints = |b: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    let floats = |b: &mut Vec<u8>, v: &[f64]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    ints(&mut sd, &[1, 1012, 164, rows.len() as u32]);
    floats(&mut sd, &[200.0, 204.0]);
    ints(&mut sd, &[1, 1, 1, 2, 1, 4]);
    floats(&mut sd, &[1.0]);
    ints(&mut sd, &[6, 3, 2, 10]);
    floats(&mut sd, &[1.0]);
    ints(&mut sd, &[6, 2]);
    for (k, (time, y)) in rows.iter().enumerate() {
        ints(&mut sd, &[k as u32 + 1]);
        floats(&mut sd, &[*time, y.iter().sum::<f64>() / 3.0, 2.0]);
        ints(&mut sd, &[1, sp.len() as u32, 0, 40, 3]);
        floats(&mut sd, &[200.0, 204.0, y[0], y[2]]);
        floats(&mut sp, &[200.0, 2.0]);
        floats(&mut sp, y);
    }
    (sd, sp)
}

const UV: [(f64, [f64; 3]); 3] = [
    (0.25, [1.5, -2.0, 3.5]),
    (0.5, [4.0, 8.0, 12.0]),
    (1.0, [0.0, 0.5, 1.0]),
];

#[test]
fn the_spectra_of_the_diode_array_are_its_matrix() {
    let (sd, sp) = spectra(&UV);
    let mut l = open(&[("DAD1.sd", &sd), ("DAD1.sp", &sp)]);
    let d = l.dad_data(0).unwrap().expect("a matrix");
    assert_eq!(d.wavelengths_nm, [200.0, 202.0, 204.0]);
    assert_eq!((d.wl_step_nm, d.duration_min), (2.0, 0.75));
    assert_eq!(d.time_min, [0.25, 0.5, 1.0]);
    assert_eq!(
        d.matrix_mau,
        [1.5, -2.0, 3.5, 4.0, 8.0, 12.0, 0.0, 0.5, 1.0]
    );
    let t = l.chromatogram(0, "DAD TWC").unwrap();
    assert_eq!((t.kind, t.unit.as_str()), (ChromKind::Pda, "mAU"));
    assert_eq!((t.time, t.intensity), (d.time_min, vec![3.0, 24.0, 1.5]));
    assert_eq!(d.twc_mau, [3.0, 24.0, 1.5]);
    assert_eq!(l.losses(0).unwrap().detectors, 0);
    let doc = l.method(0).unwrap();
    assert!(!doc.contains("\"place\":\"AcqData/DAD1"), "{doc}");
    let sources = l.mzml_header(0).unwrap().unwrap().sources;
    assert!(sources.iter().any(|s| s.ends_with("DAD1.sp")));
}

#[test]
fn a_cut_file_of_spectra_gives_those_it_holds() {
    let (sd, sp) = spectra(&UV);
    let mut l = open(&[("DAD1.sd", &sd), ("DAD1.sp", &sp[..sp.len() - 1])]);
    let d = l.dad_data(0).unwrap().expect("a matrix");
    assert_eq!((d.time_min.len(), d.matrix_mau.len()), (2, 6));
    assert_eq!(l.losses(0).unwrap().detectors, 1);
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("AcqData/DAD1.sd: 2 of 3 UV spectra read"),
        "{doc}"
    );
    // two records of the index on the same values: the second is no spectrum
    let mut twice = sd.clone();
    let at = twice[164 + 32..164 + 40].to_vec();
    twice[164 + 80 + 32..164 + 80 + 40].copy_from_slice(&at);
    let mut l = open(&[("DAD1.sd", &twice), ("DAD1.sp", &sp)]);
    assert_eq!(l.dad_data(0).unwrap().unwrap().time_min, [0.25, 1.0]);
}

#[test]
fn spectra_laid_out_in_another_way_stay_among_the_files_not_decoded() {
    let (sd, sp) = spectra(&UV);
    let mut other = sd.clone();
    other[100] = 2;
    for files in [
        vec![("DAD1.sd", other.as_slice()), ("DAD1.sp", &sp)],
        vec![("DAD1.sd", &sd[..160]), ("DAD1.sp", &sp)],
        vec![("DAD1.sd", sd.as_slice()), ("DAD1.sp", &sp[..68])],
        vec![("DAD1.sd", sd.as_slice())],
    ] {
        let mut l = open(&files);
        assert!(l.dad_data(0).unwrap().is_none());
        assert!((l.chromatograms(0).unwrap().iter()).all(|c| c.id != "DAD TWC"));
        let doc = l.method(0).unwrap();
        assert!(
            doc.contains("meta.notDecoded") && doc.contains("DAD1.sd"),
            "{doc}"
        );
    }
}
