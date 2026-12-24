//! The reader of `.UIMF` files (docs/agenti/uimf.md) on runs made in the test: the two layouts of the parameters, the frames as spectra, the drift times, damaged files.
//! Invented numbers only.
#![cfg(feature = "uimf")]

mod common_shell;
mod common_sqlite;
mod common_uimf;

use common_shell::mobility_units;
use common_uimf::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, BRUKER_NO_CALIBRATION};

fn fileset(b: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "lab/run.UIMF".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    }
}

fn open(run: &Run) -> Box<dyn Reader> {
    mzlab_lettori::open(fileset(file(run)), &Limits::sito()).unwrap()
}

fn refused(run: &Run) -> String {
    let e = mzlab_lettori::open(fileset(file(run)), &Limits::sito());
    e.err().unwrap().to_string()
}

fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

/// The m/z of a bin, with the numbers of `common_uimf::run`.
fn mz(bin: u32) -> f64 {
    (0.5 * (f64::from(bin) * 0.001 - 0.1)).powi(2)
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9 * b)
}

#[test]
fn a_frame_is_one_spectrum_with_the_counts_of_all_its_scans() {
    for old in [false, true] {
        let mut l = open(&Run { old, ..run() });
        assert_eq!(l.format().id(), "uimf");
        assert_eq!(l.samples()[0].name, "run.UIMF");
        let ix = l.index(0).unwrap().to_vec();
        let of = |k: usize| (ix[k].livello, ix[k].rt, ix[k].tic, ix[k].filtro.as_str());
        let long: i32 = (0..3000).map(|i| 1 + i % 7).sum();
        assert_eq!(of(0), (1, 0.5, 115.0 + f64::from(long), "TOF MS"), "{old}");
        assert_eq!(of(1), (2, 0.75, 11.0, "TOF MS2"));
        assert_eq!(of(2), (1, 1.0, 1000.0, "TOF MS calibration"));
        assert_eq!(ix[0].id, "frame=1 scan=10 frameType=1");
        // the scans are counted anew in every frame: the spectra are numbered by their place, each once
        let no = |k: usize| mzlab_core::idxread::scan_number(&ix[k].id, k);
        assert_eq!([no(0), no(1), no(2)], [1, 2, 3]);

        let s = l.scan(0, 0).unwrap();
        let (b, c) = (bin(10), bin(20));
        let want = [
            b - 1,
            b,
            b + 1,
            b + 2,
            c - 1,
            c,
            c + 1,
            c + 8,
            c + 9,
            c + 10,
        ];
        assert!(s.profile);
        assert!(near(&s.mz[..10], &want.map(mz)), "{:?}", &s.mz[..10]);
        assert_eq!(
            s.intensity[..10],
            [0.0, 5.0, 100.0, 0.0, 0.0, 7.0, 0.0, 0.0, 3.0, 0.0]
        );
        // the long scan is whole: a zero after each of its points and one before
        assert_eq!(s.mz.len(), 10 + 6001);
        let (y, tic) = (s.intensity.iter().map(|&y| f64::from(y)), ix[0].tic);
        assert_eq!(y.sum::<f64>(), tic);

        // the bin before the time zero is out
        let s = l.scan(0, 3).unwrap();
        assert_eq!(s.intensity, [0.0, 21.0, 0.0]);
        assert!(l.scan(0, 4).is_err() && l.index(1).is_err());
    }
}

#[test]
fn the_traces_are_of_the_ms_frames() {
    let mut l = open(&run());
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, ["TIC", "BPC"]);
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert_eq!(
        (bpc.time, bpc.intensity),
        (vec![0.5, 1.25], vec![100.0, 21.0])
    );
    assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity.len(), 2);
    assert!(l.chromatogram(0, "no").is_err());

    // a run of calibration frames alone keeps its trace
    let mut only = run();
    only.scans.retain(|s| s.frame == 3);
    let tic = open(&only).chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.intensity, [1000.0]);
}

#[test]
fn the_mzml_holds_the_drift_time_of_every_point() {
    let mut l = open(&run());
    let s = l.scan(0, 0).unwrap();
    let f = l.scan_extra(0, 0, &s).frame.unwrap();
    assert_eq!((f.term().0, f.unit()), ("MS:1003007", "ms"));
    // bin and scan: 10 to the first scan, 10 + 1 to both
    assert_eq!(f.intensity.wide()[..5], [0.0, 5.0, 40.0, 60.0, 0.0]);
    let drift: Vec<f32> = f.mobility.wide().iter().map(|&x| x as f32).collect();
    assert_eq!(drift[..5], [1.0, 1.0, 1.0, 1.2, 1.2]);
    assert_eq!(f.mz[2], f.mz[3]);
    let x = mzml(&mut *l);
    assert!(
        x.contains("MS:1002531") && x.contains("MS:1002532"),
        "source terms"
    );
    assert!(x.contains("value=\"IMS invented\""));
    assert!(x.contains("startTimeStamp=\"2015-01-02T15:04:05\""));
    assert!(x.contains(
        "name=\"raw ion mobility array\" value=\"\" unitCvRef=\"UO\" unitAccession=\"UO:0000028\""
    ));
    assert_eq!(x.matches("<spectrum ").count(), 4);
}

#[test]
fn overlapped_pulses_have_no_drift_time() {
    let mut r = run();
    let set = |r: &mut Run, name: &str, v: &str| {
        for (_, f) in &mut r.frames {
            f.iter_mut().find(|p| p.0 == name).unwrap().1 = v.into();
        }
    };
    set(&mut r, "MPBitOrder", "4");
    let mut l = open(&r);
    let s = l.scan(0, 0).unwrap();
    assert!(l.scan_extra(0, 0, &s).frame.is_none());
    set(&mut r, "Decoded", "1");
    assert!(open(&r).scan_extra(0, 0, &s).frame.is_some());
}

#[test]
fn a_run_that_starts_before_its_midnight_starts_at_zero() {
    let mut r = run();
    r.frames[0].1[0].1 = "-10".into();
    let ix = open(&r).index(0).unwrap().to_vec();
    assert_eq!((ix[0].rt, ix[1].rt), (0.0, 10.75));
}

#[test]
fn a_frame_with_no_calibration_is_counted() {
    let mut r = run();
    let slope = |f: &mut (i64, Vec<(&str, String)>)| f.1[4].1 = "0".into();
    slope(&mut r.frames[1]);
    r.frames.remove(2);
    let mut l = open(&r);
    let lost = l.losses(0).unwrap();
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (2, 2));
    assert!(
        format!("{lost:?}").contains(BRUKER_NO_CALIBRATION),
        "{lost:?}"
    );
    r.frames.iter_mut().for_each(slope);
    assert!(refused(&r).contains("no frame has an m/z calibration"));
}

#[test]
fn what_is_not_a_run_is_refused_with_its_reason() {
    let mut r = run();
    r.scans.clear();
    assert!(refused(&r).starts_with("err.file.uimfDamaged") && refused(&r).contains("no scan"));
    let mut r = run();
    r.globals[6].1 = "FOLDED".into();
    assert!(refused(&r).contains("intensities of type FOLDED"));
    let e = mzlab_lettori::open(fileset(b"not a database".to_vec()), &Limits::sito());
    assert_eq!(e.err().unwrap().key, "err.file.notThisFormat");
}

/// Every page of a run in turn is zeroed or filled with rubbish, and the file is cut at every page: a frame is read as in the whole file or counted.
#[test]
fn a_damaged_page_never_changes_a_frame_in_silence() {
    let mut run = run();
    for f in 1..=4 {
        let more = (100..180).map(|n| Scan {
            frame: f,
            scan: n,
            points: vec![(bin(12) + n as u32, 3 + f as i32)],
        });
        run.scans.extend(more);
    }
    run.scans.sort_by_key(|s| (s.frame, s.scan));
    let whole = file(&run);
    let mut l = mzlab_lettori::open(fileset(whole.clone()), &Limits::sito()).unwrap();
    let ids: Vec<String> = l.index(0).unwrap().iter().map(|e| e.id.clone()).collect();
    let first: Vec<_> = (0..4).map(|k| l.scan(0, k).unwrap()).collect();
    assert_eq!(l.losses(0).unwrap().lost(), 0);

    let page = common_sqlite::PAG;
    let mut some = [0; 2];
    for (at, how) in (1..whole.len() / page).flat_map(|p| [(p, 0), (p, 0xab), (p, 1)]) {
        let mut b = whole.clone();
        match how {
            1 => b.truncate(at * page),
            v => b[at * page..(at + 1) * page].fill(v),
        }
        let b = fileset(b);
        let Ok(mut l) = mzlab_lettori::open(b, &Limits::sito()) else {
            some[0] += 1;
            continue;
        };
        let ix = l.index(0).unwrap().to_vec();
        let mut same = 0;
        for (k, e) in ix.iter().enumerate() {
            let Ok(s) = l.scan(0, k) else { continue };
            let w = &first[ids.iter().position(|i| *i == e.id).unwrap()];
            assert_eq!((&s.mz, &s.intensity), (&w.mz, &w.intensity), "page {at}");
            assert_eq!((s.level, s.rt), (w.level, w.rt), "page {at}");
            same += 1;
        }
        let lost = l.losses(0).unwrap().lost();
        assert!(same == 4 || lost > 0, "page {at} {how}: {same} read");
        some[1] += usize::from((1..4).contains(&same));
    }
    // most pages take some of the frames with them, not the run
    assert!(some[0] > 0 && some[1] > 9, "{some:?}");
}

#[test]
fn the_file_list_says_the_mobility_as_for_the_mzml() {
    assert_eq!(mobility_units(&mut *open(&run())), [Some("ms"); 2]);
}
