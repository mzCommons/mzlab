//! The pixels of a timsTOF MALDI imaging run (`MaldiFrameInfo`): each frame says its column and row, a run of single spots says none. Invented numbers.
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::scantable::{place, PIXEL, SIZE};

mod common_sqlite;
use common_sqlite::{block2, db, leaf, tdf_tables, V};

const INFO: &str = "CREATE TABLE MaldiFrameInfo (Frame INTEGER PRIMARY KEY, Chip INTEGER, SpotName TEXT, RegionNumber INTEGER, XIndexPos INTEGER, YIndexPos INTEGER)";
/// With the place of the target.
const MOTOR: &str = "CREATE TABLE MaldiFrameInfo (Frame INTEGER PRIMARY KEY, SpotName TEXT, RegionNumber INTEGER, XIndexPos INTEGER, YIndexPos INTEGER, MotorPositionX REAL, MotorPositionY REAL)";

/// A run of `kind` with a frame for each of `rows` of `MaldiFrameInfo`.
fn run(kind: &'static str, info: &'static str, rows: &[Vec<V<'static>>]) -> Box<dyn Reader> {
    let one = block2();
    let starts: Vec<i64> = (0..rows.len()).map(|k| (k * one.len()) as i64).collect();
    let mut tables = tdf_tables(&starts, 3, &vec![1; rows.len()]);
    let meta = "CREATE TABLE GlobalMetadata (Key TEXT PRIMARY KEY, Value TEXT)";
    let row = vec![V::T("MaldiApplicationType"), V::T(kind)];
    tables.push(("GlobalMetadata", meta, leaf(&[row])));
    tables.push(("MaldiFrameInfo", info, leaf(rows)));
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = vec![
        m("analysis.tdf", db(&tables)),
        m("analysis.tdf_bin", one.repeat(rows.len())),
    ];
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
}

fn open(kind: &'static str) -> Box<dyn Reader> {
    let row = |x, y| vec![V::N, V::I(0), V::T("s"), V::I(0), V::I(x), V::I(y)];
    run(kind, INFO, &[row(41, 7), row(42, 7)])
}

fn size(l: &mut dyn Reader) -> Vec<(String, String)> {
    let mut all = l.mzml_header(0).unwrap().unwrap().run_params;
    all.retain(|(n, _)| SIZE.contains(&n.as_str()));
    all
}

fn places(kind: &'static str) -> Vec<Vec<(String, String)>> {
    let mut l = open(kind);
    (0..2)
        .map(|k| {
            let s = l.scan(0, k).unwrap();
            let mut p = l.row_extra(0, k, &s).params;
            p.retain(|(n, _)| PIXEL.contains(&n.as_str()));
            p
        })
        .collect()
}

#[test]
fn every_frame_of_an_image_says_its_pixel() {
    let want = [place(PIXEL, 41.0, 7.0), place(PIXEL, 42.0, 7.0)];
    assert_eq!(places("Imaging"), want);
}

#[test]
fn the_spots_of_single_spectra_are_no_pixels() {
    assert_eq!(places("SingleSpectra"), [vec![], vec![]]);
}

#[test]
fn the_places_of_the_target_give_the_size_of_a_pixel() {
    let row = |k: i64| {
        let (x, y) = (k % 2, k / 2);
        let motor = [30.0 * x as f64 + 0.02, 500.0 - 80.0 * y as f64];
        let [a, b] = motor.map(V::R);
        vec![V::N, V::T("s"), V::I(0), V::I(41 + x), V::I(7 + y), a, b]
    };
    let rows: Vec<_> = (0..4).map(row).collect();
    let want = [(SIZE[0], "30"), (SIZE[1], "80")].map(|(n, v)| (n.into(), v.into()));
    assert_eq!(size(&mut *run("Imaging", MOTOR, &rows)), want);
    assert_eq!(size(&mut *run("SingleSpectra", MOTOR, &rows)), []);
    // a table without the places: the image it always was
    assert_eq!(size(&mut *open("Imaging")), []);
}
