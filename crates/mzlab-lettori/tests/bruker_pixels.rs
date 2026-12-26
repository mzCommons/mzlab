//! The pixels of a timsTOF MALDI imaging run (`MaldiFrameInfo`): each frame says its column and row, a run of single spots says none. Invented numbers.
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::scantable::{place, PIXEL};

mod common_sqlite;
use common_sqlite::{block2, db, leaf, tdf_tables, V};

fn open(kind: &'static str) -> Box<dyn Reader> {
    let one = block2();
    let step = one.len() as i64;
    let mut tables = tdf_tables(&[0, step], 3, &[1, 1]);
    let meta = "CREATE TABLE GlobalMetadata (Key TEXT PRIMARY KEY, Value TEXT)";
    let row = vec![V::T("MaldiApplicationType"), V::T(kind)];
    tables.push(("GlobalMetadata", meta, leaf(&[row])));
    let info = "CREATE TABLE MaldiFrameInfo (Frame INTEGER PRIMARY KEY, Chip INTEGER, SpotName TEXT, RegionNumber INTEGER, XIndexPos INTEGER, YIndexPos INTEGER)";
    let row = |x, y| vec![V::N, V::I(0), V::T("s"), V::I(0), V::I(x), V::I(y)];
    tables.push(("MaldiFrameInfo", info, leaf(&[row(41, 7), row(42, 7)])));
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = vec![
        m("analysis.tdf", db(&tables)),
        m("analysis.tdf_bin", [one.clone(), one].concat()),
    ];
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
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
