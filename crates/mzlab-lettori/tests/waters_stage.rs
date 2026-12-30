#![cfg(feature = "waters")]
//! The place of the stage at each scan of a Waters imaging run (`Aim X Position`, `Aim Y Position` of the `.STS`) is two traces of the function and the
//! place of the scan in the image of an ion; a run without a stage, whose columns are 0, has none. Invented numbers.
mod common_waters;
use common_waters::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{Limits, Reader};

/// A side table with the two `f32` columns and a row for each of `places`.
fn sts(places: &[[f32; 2]]) -> Vec<u8> {
    let mut b = vec![0u8; 32];
    b[..2].copy_from_slice(&128u16.to_le_bytes());
    b[4..6].copy_from_slice(&8u16.to_le_bytes());
    b[6..8].copy_from_slice(&2u16.to_le_bytes());
    for (at, name) in [(0u8, b"Aim X Position"), (4, b"Aim Y Position")] {
        let mut d = [0u8; 48];
        (d[2], d[4]) = (3, at);
        d[6..20].copy_from_slice(name);
        b.extend(d);
    }
    places
        .iter()
        .flatten()
        .for_each(|v| b.extend(v.to_le_bytes()));
    b
}

fn open(places: &[[f32; 2]]) -> Box<dyn Reader> {
    let mut f = folder_file();
    f.push(("_FUNC002.STS".into(), sts(places)));
    mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key))
}

#[test]
fn the_stage_of_an_imaging_run_is_two_traces() {
    let mut l = open(&[[10.5, -2.0], [10.75, -2.0], [11.0, -2.25]]);
    let srm = l.chromatograms(0).unwrap();
    let srm = srm.iter().find(|c| c.tipo == ChromKind::Srm).unwrap();
    let time = l.chromatogram(0, &srm.id).unwrap().time;
    for (id, want) in [
        ("Aim X Position function=2", [10.5, 10.75, 11.0]),
        ("Aim Y Position function=2", [-2.0, -2.0, -2.25]),
    ] {
        let t = l.chromatogram(0, id).unwrap();
        let n = t.intensity.len();
        assert_eq!((t.kind, t.unit.as_str()), (ChromKind::Analog, "mm"));
        assert!(n > 1 && t.intensity == want[..n], "{:?}", t.intensity);
        assert_eq!(t.time, time, "the times of the scans of the channels");
    }
}

#[test]
fn a_stage_table_that_ends_early_is_told() {
    let told = |places: &[[f32; 2]]| {
        let mut f = flags_folder(0);
        f.push(("_FUNC001.STS".into(), sts(places)));
        let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
        l.losses(0).unwrap().partial()
    };
    let n = 3;
    assert!(!told(&vec![[10.5, -2.0]; n]) && !told(&vec![[0.0, 0.0]; n]));
    assert!(told(&vec![[10.5, -2.0]; n - 1]));
    let mut blank = vec![[10.5, -2.0]; n];
    blank[n - 1] = [0.0, 0.0];
    assert!(told(&blank));
}

#[test]
fn a_run_without_a_stage_has_no_such_trace() {
    let mut l = open(&[[0.0, 0.0]; 3]);
    let all = l.chromatograms(0).unwrap();
    assert!(all.iter().all(|c| !c.id.contains("Position")));
}

#[test]
fn a_scan_of_an_imaging_run_says_its_place() {
    let place = |places: &[[f32; 2]]| {
        let mut f = flags_folder(0);
        f.push(("_FUNC001.STS".into(), sts(places)));
        let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
        let s = l.scan(0, 0).unwrap();
        l.scan_extra(0, 0, &s).params
    };
    let want = mzlab_core::scantable::place(mzlab_core::scantable::STAGE, 10.5, -2.0);
    assert_eq!(place(&[[10.5, -2.0]; 3]), want);
    assert!(place(&[[0.0, 0.0]; 3]).is_empty());
}
