//! The reader of `.mbi` files (docs/agenti/mobilion-mbi.md) on two runs written by h5py (`tests/hdf5_fixtures.py`, invented numbers): `synth.mbi` as the instrument writes it
//! (chunked and packed, collision energy on and off in turn), `synth_plain.mbi` with 64-bit numbers in one piece, no `rt-tic`, a coded gate and a frame without calibration.
#![cfg(feature = "hdf5")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_shell;

use common_shell::mobility_units;
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, BRUKER_NO_CALIBRATION};
use reader_text::mzml;

const RUN: &[u8] = include_bytes!("data/hdf5/synth.mbi");
const PLAIN: &[u8] = include_bytes!("data/hdf5/synth_plain.mbi");

fn read(b: &[u8]) -> Result<Box<dyn Reader>> {
    let fs = FileSet {
        members: vec![Member {
            name: "lab/run.mbi".into(),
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

/// `RUN` with the text `from` changed to another as long.
fn changed(from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut b = RUN.to_vec();
    let at: Vec<usize> = (0..b.len() - from.len())
        .filter(|&i| b[i..].starts_with(from.as_bytes()))
        .collect();
    assert!(!at.is_empty(), "{from}");
    for i in at {
        b[i..i + to.len()].copy_from_slice(to.as_bytes());
    }
    b
}

/// The m/z of a sample with the numbers of the generator.
fn mz(sample: u32) -> f64 {
    let t = f64::from(sample) * 0.0005;
    (0.5 * (t - 1.0)).powi(2) * (1.0 - (10.0 + 2.0 * t) / 1e6)
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9 * b)
}

#[test]
fn a_frame_is_one_spectrum_with_the_counts_of_all_its_scans() {
    for (file, polarity, start) in [(RUN, -1, 0.0), (PLAIN, 1, 0.5)] {
        let mut l = open(file);
        assert_eq!(l.format().id(), "mbi");
        assert_eq!(l.samples()[0].name, "run.mbi");
        let ix = l.index(0).unwrap().to_vec();
        assert_eq!((ix[0].rt, ix[1].rt), (start, start + 0.5));
        assert_eq!((ix[0].tic, ix[1].tic), (26.0, 21.0));
        assert_eq!((ix[0].polarita, ix[0].livello), (polarity, 1));
        assert_eq!(ix[1].id, "frame=2 scan=1");

        let s = l.scan(0, 0).unwrap();
        let samples = [
            29999, 30000, 30001, 30002, 30003, 30004, 59999, 60000, 60001, 60002,
        ];
        assert!(s.profile);
        assert!(near(&s.mz, &samples.map(mz)), "{:?}", s.mz);
        assert_eq!(
            s.intensity,
            [0.0, 2.0, 9.0, 1.0, 3.0, 0.0, 0.0, 10.0, 1.0, 0.0]
        );
        let s = l.scan(0, 1).unwrap();
        assert_eq!(s.intensity, [0.0, 7.0, 14.0, 0.0]);
        assert!(l.scan(0, 9).is_err() && l.index(1).is_err());
    }
}

#[test]
fn a_frame_with_collision_energy_holds_the_fragments_of_every_ion() {
    let mut l = open(RUN);
    let ix = l.index(0).unwrap().to_vec();
    let levels: Vec<(u8, &str)> = ix.iter().map(|e| (e.livello, e.filtro.as_str())).collect();
    assert_eq!(
        levels,
        [(1, "TOF MS"), (2, "TOF MS2"), (1, "TOF MS")].map(|(l, f)| (l as _, f))
    );
    // the traces are of the others
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert_eq!(
        (bpc.time, bpc.intensity),
        (vec![0.0, 1.0], vec![10.0, 35.0])
    );
    assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity, [26.0, 95.0]);
    let x = mzml(&mut *l);
    assert_eq!(
        x.matches("name=\"collision energy\" value=\"20\"").count(),
        1
    );
    // one energy in the whole run is a setting of the source, not a second kind of frame
    let mut l = open(&changed(
        "\"collision_energy_v\": 0.0",
        "\"collision_energy_v\": 9.0",
    ));
    assert!(l.index(0).unwrap().iter().all(|e| e.livello == 1));
}

#[test]
fn the_mzml_holds_the_drift_time_of_every_point() {
    let mut l = open(RUN);
    let s = l.scan(0, 0).unwrap();
    let f = l.scan_extra(0, 0, &s).frame.unwrap();
    assert_eq!((f.term().0, f.unit()), ("MS:1003007", "ms"));
    // sample 30001 is in the first scan and in the third, 0.5 ms later
    assert_eq!(f.intensity.wide()[..5], [0.0, 2.0, 5.0, 4.0, 1.0]);
    assert_eq!(f.mobility.wide()[..5], [0.0, 0.0, 0.0, 0.5, 0.0]);
    assert_eq!(f.mz[2], f.mz[3]);
    let x = mzml(&mut *l);
    for part in [
        "MS:1001185",
        "MS:1001186",
        "MOBILion SLIM ion mobility, Invented TOF 1",
        "startTimeStamp=\"2015-01-02T03:04:05Z\"",
        "name=\"raw ion mobility array\" value=\"\" unitCvRef=\"UO\" unitAccession=\"UO:0000028\"",
    ] {
        assert!(x.contains(part), "{part}");
    }
    assert_eq!(x.matches("<spectrum ").count(), 3);
    assert_eq!(mobility_units(&mut *l), [Some("ms"); 2]);

    // the scans of a coded gate are not drift times
    let mut l = open(PLAIN);
    let s = l.scan(0, 0).unwrap();
    assert!(l.scan_extra(0, 0, &s).frame.is_none());
}

#[test]
fn the_document_of_the_run_has_the_readings_as_fields() {
    let d = open(RUN).method(0).unwrap();
    for part in [
        "\"model\":\"Invented TOF 1\"",
        "\"key\":\"Funnel.pressure\",\"value\":\"2.5\"",
        "\"key\":\"Heater.temperature\",\"value\":\"40\"",
        "\"key\":\"Guard.bias\",\"value\":\"5.0\"",
        "\"key\":\"usr-name\",\"value\":\"nobody\",\"identity\":true",
    ] {
        assert!(d.contains(part), "{part} in {d}");
    }
    assert!(!d.contains("smp-type"), "an attribute that says nothing");
    let h = open(RUN).scan_header(0, 1).unwrap();
    let start = h.iter().find(|f| f.name == "frm-start-time").unwrap();
    assert_eq!(start.valore, "30.0");
}

#[test]
fn a_frame_with_no_calibration_is_counted() {
    via_session::loses_the_same(|| open(PLAIN));
    let mut l = open(PLAIN);
    let lost = l.losses(0).unwrap();
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (2, 1));
    assert!(
        format!("{lost:?}").contains(BRUKER_NO_CALIBRATION),
        "{lost:?}"
    );
    let e = read(&changed("\"slope\": 0.5", "\"slope\": 0.0")).err();
    let e = e.unwrap().to_string();
    assert!(e.starts_with("err.file.mbiDamaged"), "{e}");
    assert!(e.contains("no frame has an m/z calibration"), "{e}");
}

#[test]
fn what_is_not_a_run_is_refused_with_its_reason() {
    let other = include_bytes!("data/hdf5/not_mzmlb.h5");
    let e = read(other).err().unwrap();
    assert_eq!(e.key, "err.file.mbiDamaged");
    assert!(e.to_string().contains("data-description is missing"), "{e}");
    let e = read(b"not an HDF5 file").err().unwrap();
    assert_eq!(e.key, "err.file.notThisFormat");
}

/// Every stretch of a run in turn is zeroed or filled with rubbish, and the file is cut at each: a frame is read as in the whole file or counted.
#[test]
fn a_damaged_part_never_changes_a_frame_in_silence() {
    const PART: usize = 256;
    let mut l = open(RUN);
    let ids: Vec<String> = l.index(0).unwrap().iter().map(|e| e.id.clone()).collect();
    let first: Vec<_> = (0..3).map(|k| l.scan(0, k).unwrap()).collect();
    assert_eq!(l.losses(0).unwrap().lost(), 0);
    let mut some = [0; 2];
    for (at, how) in (0..RUN.len() / PART).flat_map(|p| [(p, 0), (p, 0xab), (p, 1)]) {
        let mut b = RUN.to_vec();
        match how {
            1 => b.truncate(at * PART),
            v => b[at * PART..(at + 1) * PART].fill(v),
        }
        let Ok(mut l) = read(&b) else {
            some[0] += 1;
            continue;
        };
        let ix = l.index(0).unwrap().to_vec();
        let mut same = 0;
        for (k, e) in ix.iter().enumerate() {
            let Ok(s) = l.scan(0, k) else { continue };
            let w = &first[ids.iter().position(|i| *i == e.id).unwrap()];
            assert_eq!(s.intensity, w.intensity, "part {at} {how}");
            assert_eq!((&s.mz, s.rt), (&w.mz, w.rt), "part {at} {how}");
            same += 1;
        }
        let lost = l.losses(0).unwrap().lost();
        assert!(same == 3 || lost > 0, "part {at} {how}: {same} read");
        some[1] += usize::from((1..3).contains(&same));
    }
    // most parts take some of the frames with them, not the run
    assert!(some[0] > 0 && some[1] > 9, "{some:?}");
}
