//! A timsTOF run recalibrated after the acquisition (`calibration.sqlite`): the last state gives the masses and the mobility, and a file that cannot be used
//! leaves those of the acquisition and is said (synthetic folder, invented numbers).
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_baf;
mod common_sqlite;
use common_sqlite::{pasef, recal};

const FRAMES: i64 = 11;

fn open(recal: Option<Vec<u8>>) -> Box<dyn Reader> {
    let (tdf, bin) = pasef::folder_mobility(1, 400, 200, 2);
    let mut files = vec![("analysis.tdf", tdf), ("analysis.tdf_bin", bin)];
    files.extend(recal.map(|b| ("calibration.sqlite", b)));
    folder(files)
}

fn folder(files: Vec<(&str, Vec<u8>)>) -> Box<dyn Reader> {
    let members = files.into_iter().map(|(n, b)| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    });
    let members = members.collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
}

/// The m/z of every spectrum, and the mzML.
fn read(r: &mut dyn Reader) -> (Vec<Vec<f64>>, String) {
    let n = r.index(0).unwrap().len();
    let mz = (0..n).map(|k| r.scan(0, k).unwrap().mz.to_vec()).collect();
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(r, 0, &mut out, &mut |_, _| {}).unwrap();
    (mz, String::from_utf8(out).unwrap())
}

/// The first `inverse reduced ion mobility` of the mzML.
fn mobility(text: &str) -> f64 {
    let at = text
        .split("name=\"inverse reduced ion mobility\" value=\"")
        .nth(1);
    at.unwrap().split('"').next().unwrap().parse().unwrap()
}

#[test]
fn the_last_state_gives_the_masses_and_the_mobility() {
    let (before, plain) = read(&mut *open(None));
    let mut r = open(Some(recal::file(&[0.5, 0.25], FRAMES)));
    let (after, text) = read(&mut *r);
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().flatten().zip(after.iter().flatten()) {
        assert!((a - 0.25 - b).abs() < 1e-9, "{a} {b}");
    }
    let (a, b) = (1.0 / mobility(&plain), 1.0 / mobility(&text));
    assert!((a + 0.25 - b).abs() < 1e-9, "{a} {b}");
    assert!(!r.losses(0).unwrap().partial());
    let method = r.method(0).unwrap();
    for part in [
        "CalibrationState",
        "2026-02-03",
        "Invented",
        "calibration.sqlite",
    ] {
        assert!(method.contains(part), "{part}");
    }
}

#[test]
fn a_recalibration_that_cannot_be_used_leaves_the_masses_of_the_run() {
    let (before, _) = read(&mut *open(None));
    let whole = recal::file(&[0.5], FRAMES);
    let cut = whole[..whole.len() - 5000].to_vec();
    // a file cut short, one of another run (the last frame has no law), one that is not a database
    for b in [cut, recal::file(&[0.5], FRAMES - 1), vec![1; 4096]] {
        let mut r = open(Some(b));
        assert_eq!(read(&mut *r).0, before);
        assert_eq!(r.losses(0).unwrap().cause, "warn.bruker.recalibration");
    }
    // no program wrote a state: nothing to say
    let mut r = open(Some(recal::file(&[], FRAMES)));
    assert_eq!(read(&mut *r).0, before);
    assert!(!r.losses(0).unwrap().partial());
}

/// A Q-TOF run (`analysis.baf`): the state comes before `Calibrator.ami`, as in the Bruker programs.
#[test]
fn the_last_state_gives_the_masses_of_a_baf_run_too() {
    let baf = common_baf::every_kind().bytes();
    let [delay, step, t0, k, ..] = common_baf::EASY;
    let mut other = common_baf::EASY;
    other[3] *= 1.0 + 20e-6;
    let ami = common_baf::ami(&common_baf::tof10(other, 0.0, None));
    let n = folder(vec![("analysis.baf", baf.clone())])
        .index(0)
        .unwrap()
        .len() as i64;
    let read = |frames: i64, ami: Option<&Vec<u8>>| {
        let state = recal::file_of([delay, step, t0, k], &[0.5, 0.25], frames);
        let mut files = vec![("analysis.baf", baf.clone()), ("calibration.sqlite", state)];
        files.extend(ami.map(|b| ("Calibrator.ami", b.clone())));
        let mut r = folder(files);
        let partial = r.losses(0).unwrap().partial();
        let (mz, text) = self::read(r.as_mut());
        (mz[0][10], text, partial)
    };
    for ami in [None, Some(&ami)] {
        let (mz, text, partial) = read(n, ami);
        assert!((mz - 143.75).abs() < 1e-9 && !partial, "{mz}");
        assert!(
            text.contains("calibration.sqlite, one for each spectrum")
                && text.contains("2026-02-03")
        );
    }
    // a state that leaves a spectrum out is not used
    let (mz, _, partial) = read(n - 2, None);
    assert!((mz - 144.0).abs() < 1e-9 && partial, "{mz}");
}

/// An FT-ICR run: the state gives the constants, the axis of frequencies stays that of the acquisition.
#[test]
fn the_last_state_gives_the_masses_of_an_ft_icr_run() {
    use common_baf::{ft, samples, Coding, Run, Spec, POSITIVE_MS1};
    let mut s = Spec::new(POSITIVE_MS1, 1000);
    s.calibration = ft(1.0, 2e8, 2200, 1e6);
    s.profile = Some((samples(&[(1100, 8000)]), Coding::Zlib));
    let baf = Run::new(vec![s]).bytes();
    let read = |state: Option<Vec<u8>>| {
        let mut files = vec![("analysis.baf", baf.clone())];
        files.extend(state.map(|b| ("calibration.sqlite", b)));
        let mut r = folder(files);
        let partial = r.losses(0).unwrap().partial();
        let (mz, text) = self::read(r.as_mut());
        (mz[0].clone(), text, partial)
    };
    let (own, _, _) = read(None);
    // mode 4: m/z = c3 / (frequency + c2)
    let (mz, text, partial) = read(Some(recal::file_ft(4, [0.0, 1.0, 2.0002e8], 1)));
    assert!(!partial);
    assert!(
        mz.iter()
            .zip(&own)
            .all(|(a, b)| (a / b - 1.0001).abs() < 1e-9),
        "{mz:?} {own:?}"
    );
    assert!(text.contains("calibration.sqlite, one for each spectrum"));
    // a kind of law this program does not know is said
    let (mz, _, partial) = read(Some(recal::file_ft(9, [0.0, 1.0, 2.0002e8], 1)));
    assert!(mz == own && partial);
}
