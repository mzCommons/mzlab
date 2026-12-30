//! The reader of the `.datx` of the Advion expression CMS (docs/agenti/rare.md) on invented runs: every point, the settings, cut and damaged copies.
#![cfg(feature = "rare")]

mod common_rare;
#[path = "shared/reader_text.rs"]
mod reader_text;

use common_rare::advion::{datx, heights, mz, parts, scans, zip, Scan, POINTS, SCANS};
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED, TRUNCATED};
use reader_text::mzml;

fn read(b: Vec<u8>) -> Result<Box<dyn Reader>> {
    let m = Member {
        name: "lab/run.DATX".into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    mzlab_lettori::open(FileSet { members: vec![m] }, &Limits::sito())
}

/// Spectrum `k` on every point of the axis: those the reader leaves out are zeros.
fn whole(l: &mut dyn Reader, k: usize) -> Vec<f64> {
    let s = l.scan(0, k).unwrap();
    assert!(s.profile && s.level == 1);
    let mut y = vec![0.0; POINTS];
    let mut last = None;
    let high = s.wide.clone();
    let high = high.unwrap_or_else(|| s.intensity.iter().map(|v| f64::from(*v)).collect());
    for (m, v) in s.mz.iter().zip(high) {
        let i = (0..POINTS).find(|i| mz(*i) == *m).unwrap();
        assert!(last < Some(i));
        (last, y[i]) = (Some(i), v);
    }
    y
}

#[test]
fn every_point_of_a_run_comes_back() {
    let mut l = read(datx()).unwrap();
    assert_eq!(l.format().id(), "advion-datx");
    assert!(!l.losses(0).unwrap().partial());
    let rows = l.index(0).unwrap().to_vec();
    assert_eq!(rows.len(), SCANS.len());
    // the order of the reads does not matter
    for k in [3, 1, 0, 2] {
        let want = heights(&SCANS[k]);
        assert_eq!(whole(&mut *l, k), want, "{k}");
        assert_eq!(rows[k].tic, want.iter().sum::<f64>());
        assert!((rows[k].rt - SCANS[k].0 / 60.0).abs() < 1e-12);
        assert_eq!(rows[k].polarita, 1);
    }
    // a run of zeros keeps its ends: the curve comes back to the ground on both sides of a peak
    let s = l.scan(0, 0).unwrap();
    let at = |i: &usize| mz(*i);
    let kept: Vec<f64> = [0, 9, 10, 11, 12, 13, 39, 40, 41, 59]
        .iter()
        .map(at)
        .collect();
    assert_eq!(s.mz, kept);
}

#[test]
fn the_settings_go_in_the_mzml_and_in_the_method() {
    let text = mzml(&mut *read(datx()).unwrap());
    for t in [
        "MS:1000130",
        "MS:1000070",
        "MS:1000081",
        "expression CMS-L",
        "2020-01-02T03:04:05",
        "CMS-0000-0000",
        "name=\"scan window lower limit\" value=\"100",
    ] {
        assert!(text.contains(t), "{t}");
    }
    let method = read(datx()).unwrap().method(0).unwrap();
    for t in [
        "ionSource.temperature",
        "calibration.segment.2.slope",
        "Mass Express 1.2.3",
    ] {
        assert!(method.contains(t), "{t}");
    }
    assert!(!method.contains("unused"));
    let mut l = read(zip(&parts(true))).unwrap();
    assert!(l.index(0).unwrap().iter().all(|r| r.polarita == -1));
    assert!(mzml(&mut *l).contains("MS:1000129"));
}

#[test]
fn a_cut_copy_keeps_the_whole_scans_and_says_how_many_are_missing() {
    cut_copies(&datx());
    // a long run is written with the packed size of its spectra after them
    let mut b = datx();
    let name = b.windows(11).position(|w| w == b"run.spectra").unwrap();
    let head = name - "run/".len() - 30;
    b[head + 6] |= 8;
    b[head + 14..head + 22].fill(0);
    cut_copies(&b);
}

fn cut_copies(b: &[u8]) {
    // the list of the files is lost, the spectra are not
    let end = b.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let mut l = read(b[..end].to_vec()).unwrap();
    assert!(!l.losses(0).unwrap().partial());
    assert_eq!(l.index(0).unwrap().len(), 4);
    let mut seen = [false; 5];
    let spectra = b.windows(11).position(|w| w == b"run.spectra").unwrap();
    for end in spectra..end {
        match read(b[..end].to_vec()) {
            Ok(mut l) => {
                let n = l.index(0).unwrap().len();
                let lost = l.losses(0).unwrap();
                assert_eq!((lost.declared, lost.read), (4, n));
                assert!(n == 4 || lost.cause == TRUNCATED);
                for (k, scan) in SCANS.iter().enumerate().take(n) {
                    assert_eq!(whole(&mut *l, k), heights(scan));
                }
                seen[n] = true;
            }
            Err(e) => {
                assert_eq!(e.key, "err.file.exchangeDamaged");
                seen[0] = true;
            }
        }
    }
    assert!(seen[0] && seen[1..4].contains(&true), "{seen:?}");
}

/// The run with one of its files changed.
fn changed(name: &str, change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut all = parts(false);
    let part = all.iter_mut().find(|p| p.0.ends_with(name)).unwrap();
    change(&mut part.1);
    zip(&all)
}

#[test]
fn a_damaged_scan_is_an_error_of_that_scan_alone() {
    // one run more than the scan has
    let mut l = read(changed(".spectra", |b| b[6] += 1)).unwrap();
    let e = l.scan(0, 0).err().unwrap();
    assert_eq!(e.key, "err.file.exchangeDamaged");
    assert_eq!(whole(&mut *l, 1), heights(&SCANS[1]));
    let total = heights(&SCANS[1]).iter().sum::<f64>();
    assert_eq!(l.index(0).unwrap()[1].tic, total);
}

#[test]
fn what_is_not_read_is_refused() {
    let text = |a: &'static str, z: &'static str| {
        changed(".scans", move |b| {
            *b = String::from_utf8(b.clone())
                .unwrap()
                .replace(a, z)
                .into_bytes();
        })
    };
    let floats = text("AsFloat>false", "AsFloat>true");
    let short = changed(".masses", |b| b.truncate(8));
    let mut none = parts(false);
    none.pop();
    for b in [floats, short, zip(&none)] {
        let e = read(b).err().unwrap();
        assert_eq!(e.key, "err.file.exchangeDamaged", "{e:?}");
    }
    // the same ending of other programs
    let other = zip(&[("walk/steps.csv", b"1,2".to_vec())]);
    for b in [other, b"activity of a day".to_vec()] {
        let e = read(b).err().unwrap();
        assert!(e.key.starts_with("err.file.not"), "{e:?}");
    }
}

/// A scan with too many counts to be packed is a number for each point. After a scan that could not be written the next one has its place in the file.
#[test]
fn plain_scans_are_read_and_those_never_written_are_counted() {
    let mut all = parts(false);
    let points = |s: &Scan| {
        heights(s)
            .iter()
            .flat_map(|v| (*v as u32).to_le_bytes())
            .collect()
    };
    let plain: [Vec<u8>; 2] = [points(&SCANS[0]), points(&SCANS[1])];
    let n = 4 * POINTS;
    let places = [(0, n), (n, 200), (n, 300), (n, n)];
    let list = scans(
        [&SCANS[0], &SCANS[2], &SCANS[3], &SCANS[1]]
            .into_iter()
            .zip(places),
    );
    all[4].1 = list.into_bytes();
    all[6].1 = plain.concat();
    let mut l = read(zip(&all)).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!(
        (lost.declared, lost.read, lost.cause),
        (4, 2, SPECTRUM_DAMAGED)
    );
    for (k, scan) in SCANS.iter().enumerate().take(2) {
        assert_eq!(whole(&mut *l, k), heights(scan));
        assert_eq!(l.index(0).unwrap()[k].rt, scan.0 / 60.0);
    }
    // the runs of zeros give their ends only
    assert!(l.scan(0, 0).unwrap().mz.len() < POINTS);
}
