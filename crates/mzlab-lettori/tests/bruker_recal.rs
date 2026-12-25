//! A timsTOF run recalibrated after the acquisition (`calibration.sqlite`): the last state gives the masses and the mobility, and a file that cannot be used
//! leaves those of the acquisition and is said (synthetic folder, invented numbers).
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_sqlite;
use common_sqlite::{pasef, recal};

const FRAMES: i64 = 11;

fn open(recal: Option<Vec<u8>>) -> Box<dyn Reader> {
    let (tdf, bin) = pasef::folder_mobility(1, 400, 200, 2);
    let mut files = vec![("analysis.tdf", tdf), ("analysis.tdf_bin", bin)];
    files.extend(recal.map(|b| ("calibration.sqlite", b)));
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
