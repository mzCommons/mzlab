//! The reader of the Axima instruments (docs/agenti/axima-run.md) on a set made in the test: the points and their masses, what the settings say, a missing file, a cut one. Invented numbers only.
#![cfg(feature = "axima")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_axima;

use common_axima::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use mzlab_lettori::pair::{is_part_in_dir, others_in_dir};
use reader_text::mzml;

fn open(files: Vec<(String, Vec<u8>)>) -> Result<Box<dyn Reader>, String> {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito()).map_err(|e| e.to_string())
}

/// The points above zero.
fn seen(l: &mut dyn Reader) -> Vec<(f64, f32)> {
    let s = l.scan(0, 0).unwrap();
    let all = s.mz.iter().copied().zip(s.intensity.iter().copied());
    all.filter(|p| p.1 > 0.0).collect()
}

fn starts(got: &[(f64, f32)], all: &[(f64, f32)]) -> bool {
    let near = |(a, b): (&(f64, f32), &(f64, f32))| (a.0 - b.0).abs() < 1e-9 && a.1 == b.1;
    got.len() <= all.len() && got.iter().zip(all).all(near)
}

fn made() -> Vec<(f64, f32)> {
    let peak = |(at, counts): (usize, [u32; 5])| {
        let point = move |(k, n): (usize, u32)| (mz(at + k), n as f32);
        counts.into_iter().enumerate().map(point)
    };
    PEAKS.into_iter().flat_map(peak).collect()
}

#[test]
fn the_three_files_are_one_spectrum() {
    for turn in 0..3 {
        let mut files = set("day/Spot0001");
        files.rotate_left(turn);
        let mut l = open(files).unwrap();
        assert_eq!(l.format().id(), "axima-run");
        assert!(starts(&seen(&mut *l), &made()));
        assert_eq!(seen(&mut *l).len(), made().len());
        let s = l.scan(0, 0).unwrap();
        assert!(s.profile && s.mz.is_sorted());
        // the zeros beside each peak keep its shape
        let first = s.intensity.iter().position(|y| *y > 0.0).unwrap();
        assert_eq!(s.intensity[first - 1], 0.0);
        assert!((s.mz[first - 1] - mz(PEAKS[0].0 - 1)).abs() < 1e-9);
        let e = &l.index(0).unwrap()[0];
        assert_eq!((e.livello, e.polarita), (3, -1));
        assert_eq!(e.precursore, Some(f64::from(IONS[1])));
        let text = mzml(&mut *l);
        for has in ["Axima Test", "2020-01-02T03:04:05Z", "812.50, 640.25"] {
            assert!(text.contains(has), "{has}");
        }
        assert_eq!(l.losses(0).unwrap().cause, "");
    }
}

#[test]
fn a_set_without_a_file_names_it() {
    for missing in [1, 2] {
        let mut files = set("Spot0001");
        files.remove(missing);
        let e = open(files).err().unwrap();
        assert!(e.contains("err.file.aximaSet"), "{e}");
        assert!(e.contains("Spot0001.run"), "{e}");
        assert!(e.contains([".raw", ".cal"][missing - 1]), "{e}");
    }
    // `.run` names other files too
    let e = open(vec![("setup.run".into(), b"#!/bin/sh".to_vec())]);
    assert!(e.err().unwrap().contains("err.file.not"));
}

#[test]
fn a_cut_raw_keeps_its_points_and_says_so() {
    let whole = raw();
    for n in (0..whole.len() - 4).step_by(3) {
        let mut files = set("a");
        files[1].1.truncate(n);
        match open(files) {
            Err(e) => assert!(e.contains("err.file.exchangeDamaged"), "{n}: {e}"),
            Ok(mut l) => {
                let got = seen(&mut *l);
                assert!(starts(&got, &made()), "{n}");
                assert_eq!(l.losses(0).unwrap().cause, TRUNCATED, "{n}");
            }
        }
    }
    let mut files = set("a");
    files[2].1.truncate(120);
    assert!(open(files).err().unwrap().contains("no calibration"));
}

#[test]
fn the_folder_gives_the_files_of_a_run() {
    let d = std::env::temp_dir().join(format!("mzlab-axima-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let at = |n: &str| d.join(n);
    for n in ["a.run", "a.RAW", "a.cal", "b.raw", "c.run"] {
        std::fs::write(at(n), b"x").unwrap();
    }
    assert_eq!(others_in_dir(&at("a.run")), [at("a.RAW"), at("a.cal")]);
    assert!(others_in_dir(&at("c.run")).is_empty());
    assert!(is_part_in_dir(&at("a.RAW")) && is_part_in_dir(&at("a.cal")));
    assert!(!is_part_in_dir(&at("b.raw")) && !is_part_in_dir(&at("a.run")));
    std::fs::remove_dir_all(&d).unwrap();
}

/// The `.raw` alone (docs: a file of another maker, or cut, keeps the refusal of a damaged copy).
#[test]
#[cfg(any(feature = "thermo", feature = "tutte"))]
fn the_counts_alone_name_the_files_they_lack() {
    let alone = |b: Vec<u8>| open(vec![("run/Spot0001.raw".into(), b)]).err().unwrap();
    let e = alone(raw());
    assert!(e.contains("err.file.aximaSet"), "{e}");
    assert!(
        e.contains(".run, .cal") && e.contains("Spot0001.raw"),
        "{e}"
    );
    let mut files = set("Spot0001");
    files.remove(0);
    let e = open(files).err().unwrap();
    assert!(
        e.contains("err.file.aximaSet") && !e.contains(".cal"),
        "{e}"
    );
    for n in 1..raw().len() {
        let e = alone(raw()[..n].to_vec());
        assert!(e.contains("err.file.notThisFormat"), "{n}: {e}");
    }
    for other in [
        vec![0; 64],
        vec![0, 0, 0, 0x80],
        [vec![7; 60], vec![0, 0, 0, 0x80]].concat(),
    ] {
        assert!(alone(other).contains("err.file.notThisFormat"));
    }
}

/// Zeros at the end of the `.cal` leave no second curve, and the masses stop there or are wrong: the spectrum is counted as damaged. A whole one is not.
#[test]
fn a_calibration_whose_end_is_blank_is_told() {
    let with = |b: Vec<u8>| {
        let mut files = set("Spot0001");
        files[2].1 = b;
        open(files).unwrap().losses(0).unwrap()
    };
    assert!(!with(cal()).partial());
    let end = cal().len() - 4;
    for zeros in [8, 40, 96] {
        let mut b = cal();
        b[end - zeros..].fill(0);
        assert_eq!(with(b).lost(), 1, "{zeros}");
    }
}
