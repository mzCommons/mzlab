//! The reader of the `.dat` files of the ELEMENT ICP-MS (docs/agenti/element-dat.md) on runs made in the test: detectors, cut files, damaged scans, other `.dat` files. Invented numbers only.
#![cfg(feature = "element")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_element;

use common_element::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open_all(files: Vec<(&str, Vec<u8>)>) -> Result<Box<dyn Reader>, String> {
    let member = |(name, b): (&str, Vec<u8>)| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let fs = FileSet {
        members: files.into_iter().map(member).collect(),
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn open(b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    open_all(vec![("day/run1.DAT", b)])
}

fn ids(l: &mut dyn Reader) -> Vec<String> {
    let all = l.chromatograms(0).unwrap();
    all.into_iter().map(|c| c.id).collect()
}

fn warned(l: &mut dyn Reader) -> Vec<String> {
    let m: serde_json::Value = serde_json::from_str(&l.method(0).unwrap()).unwrap();
    let all = m["warnings"].as_array().into_iter().flatten();
    all.map(|w| w["key"].as_str().unwrap().to_string())
        .collect()
}

/// Mean of the two readings of the counter.
fn counted(k: usize, m: usize) -> f64 {
    let one = |second| {
        let (value, exponent) = reading(k, m, second);
        f64::from(value) * f64::from(1u32 << exponent)
    };
    (one(false) + one(true)) / 2.0
}

fn has(ids: &[String], mass: usize, detector: &str) -> Option<String> {
    let start = format!("SIM SIC Q1={}", MASSES[mass]);
    let end = format!("name={detector}");
    let mut found = ids
        .iter()
        .filter(|i| i.starts_with(&start) && i.ends_with(&end));
    found.next().cloned()
}

#[test]
fn every_mass_has_a_trace_for_each_detector() {
    let mut l = open(run().bytes()).unwrap();
    assert_eq!(l.format().id(), "thermo-element");
    assert!(l.index(0).unwrap().is_empty());
    let all = ids(&mut *l);
    // the Faraday cup measured the last mass only
    assert_eq!(all.len(), 7, "{all:?}");
    for m in 0..MASSES.len() {
        let id = has(&all, m, "pulse").unwrap_or_else(|| panic!("{all:?}"));
        let t = l.chromatogram(0, &id).unwrap();
        assert_eq!(t.unit, "counts per second");
        // the counter tripped in scan 5 for the last mass: that point is left out
        let kept: Vec<usize> = (0..12).filter(|&k| m != 2 || k != 5).collect();
        assert_eq!(t.time.len(), kept.len(), "{id}");
        let ratio: Vec<f64> = (kept.iter().zip(&t.intensity))
            .map(|(&k, y)| y / counted(k, m))
            .collect();
        assert!(
            ratio.iter().all(|r| (r / ratio[0] - 1.0).abs() < 1e-9),
            "{id}: {ratio:?}"
        );
        assert!(t.time.windows(2).all(|w| w[0] < w[1]));
        let id = has(&all, m, "analog").unwrap_or_else(|| panic!("{all:?}"));
        let t = l.chromatogram(0, &id).unwrap();
        assert_eq!((t.time.len(), t.unit.as_str()), (12, "analog counts"));
    }
    let id = has(&all, 2, "faraday").unwrap();
    assert_eq!(l.chromatogram(0, &id).unwrap().unit, "faraday counts");
    assert_eq!(l.losses(0).unwrap().cause, "");
}

#[test]
fn a_run_in_two_resolutions_keeps_them_apart() {
    let r = Run {
        resolution: |k| if k % 2 == 0 { 300 } else { 4_000 },
        faraday: false,
        ..run()
    };
    let mut l = open(r.bytes()).unwrap();
    let all = ids(&mut *l);
    assert_eq!(all.len(), 12, "{all:?}");
    let of = |r: &str| all.iter().filter(|i| i.contains(r)).count();
    assert_eq!((of("R300"), of("R4000")), (6, 6), "{all:?}");
}

#[test]
fn the_mzml_keeps_the_traces_and_their_unit() {
    let mut l = open(run().bytes()).unwrap();
    let text = mzml(&mut *l);
    assert_eq!(text.matches("<chromatogram ").count(), 7);
    let unit = r#"<userParam name="unit" value="counts per second""#;
    assert_eq!(text.matches(unit).count(), 3);
    assert!(text.contains("MS:1000059"), "inductively coupled plasma");
}

#[test]
fn a_cut_file_keeps_the_whole_scans_and_says_so() {
    let r = run();
    let (b, starts) = (r.bytes(), r.starts());
    let mut whole = open(b.clone()).unwrap();
    for k in [1, 4, 11] {
        // in the middle of scan `k`
        let mut l = open(b[..starts[k] + 220].to_vec()).unwrap();
        let id = has(&ids(&mut *l), 0, "pulse").unwrap();
        let (a, w) = (
            l.chromatogram(0, &id).unwrap(),
            whole.chromatogram(0, &id).unwrap(),
        );
        assert!(
            a.time.len() == k || a.time.len() == k + 1,
            "{}",
            a.time.len()
        );
        assert_eq!(a.intensity[..k], w.intensity[..k]);
        assert_eq!(l.losses(0).unwrap().cause, TRUNCATED);
        assert!(warned(&mut *l).contains(&"meta.truncated".to_string()));
    }
    // nothing measured
    let e = open(b[..FIRST].to_vec()).err().unwrap();
    assert!(e.contains("err.file.elementDamaged"), "{e}");
}

#[test]
fn a_damaged_scan_costs_that_scan_only() {
    let r = run();
    let mut b = r.bytes();
    let at = r.starts()[3];
    b[at..at + 188].fill(0x55);
    let mut l = open(b).unwrap();
    let id = has(&ids(&mut *l), 0, "pulse").unwrap();
    assert_eq!(l.chromatogram(0, &id).unwrap().time.len(), 11);
    assert_eq!(l.losses(0).unwrap().cause, TRUNCATED);
}

#[test]
fn the_first_bytes_tell_the_format_and_not_the_name() {
    assert!(open_all(vec![("a.bin", run().bytes())]).is_ok());
    // the start of the file is damaged: the scans tell it
    let mut b = run().bytes();
    b[..16].fill(0);
    assert!(open(b).is_ok());
    // with the settings beside it
    let pair = vec![("a.dat", run().bytes()), ("a.inf", b"settings".to_vec())];
    assert_eq!(ids(&mut *open_all(pair).unwrap()).len(), 7);
    // `.dat` is the name of many other files
    for other in [
        vec![0; 4_000],
        b"time,signal\n1,2\n".repeat(300),
        Vec::new(),
    ] {
        assert!(open(other).is_err());
    }
}
