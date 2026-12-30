//! The reader of `.sms` files (docs/agenti/varian-sms.md) on a run made in the test: packed peaks, a segment with the filament off, cut and damaged files. Invented numbers only.
#![cfg(feature = "xms")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_xms;

use common_xms::{sms::*, MS_DATA};
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED, TRUNCATED};
use reader_text::mzml;

fn open(b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: "day/run1.SMS".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn points(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(0, k).unwrap();
    let y = s.intensity.iter().map(|y| f64::from(*y));
    s.mz.iter().copied().zip(y).collect()
}

#[test]
fn every_scan_has_its_time_its_range_and_its_peaks() {
    let mut l = open(run()).unwrap();
    assert_eq!(l.format().id(), "varian-sms");
    let e = l.index(0).unwrap().to_vec();
    assert_eq!(e.len(), EMPTY + FULL);
    // the filament is off: the scans are there, with nothing in them
    assert_eq!((e[1].filtro.as_str(), e[1].tic), ("", 0.0));
    assert!(points(&mut *l, 1).is_empty());
    let last = &e[EMPTY + 4];
    let got = (
        last.id.as_str(),
        last.rt,
        last.livello,
        last.filtro.as_str(),
    );
    assert_eq!(got, ("scan=8", time(EMPTY + 4), 1, "scan 45-400"));
    assert_eq!(points(&mut *l, EMPTY + 4), read(4));
    assert_eq!(last.tic, read(4).iter().map(|p| p.1).sum::<f64>());
    assert_eq!(last.base_peak, Some(5_000_004.0));
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.time.len(), EMPTY + FULL);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.cause), (12, 12, ""));
}

#[test]
fn the_mzml_and_the_method_say_what_the_file_says_of_the_run() {
    let mut l = open(run()).unwrap();
    let text = mzml(&mut *l);
    for has in [
        "MS:1000264",
        "MS:1000776",
        "Mix 7",
        "2020-01-02T03:04:05Z",
        "id=\"run1\"",
        "name=\"ion injection time\" value=\"12.5\"",
        "name=\"scan window upper limit\" value=\"400\"",
    ] {
        assert!(text.contains(has), "{has}");
    }
    assert!(!text.contains("MS:1000081") && !text.contains("accession=\"\""));
    let m = l.method(0).unwrap();
    for has in ["MS Workstation Version 6.1", "EI scan", "DELAY", "25000"] {
        assert!(m.contains(has), "{has}: {m}");
    }
}

/// Of a file cut at any length: an error with a key, or the scans before the cut with the loss said.
#[test]
fn a_cut_file_gives_the_scans_before_the_cut_and_says_so() {
    let whole = run();
    let from = |i: usize, at: usize| {
        u32::from_le_bytes(whole[38 + 50 * i + at..][..4].try_into().unwrap()) as usize
    };
    let end = from(0, 4);
    let mut partial = 0;
    for n in 0..end {
        match open(whole[..n].to_vec()) {
            Err(e) => assert!(e.contains("err.file."), "{n}: {e}"),
            Ok(mut l) => {
                let lost = l.losses(0).unwrap();
                assert_eq!((lost.declared, lost.cause), (12, TRUNCATED), "{n}");
                assert!(lost.read < 12, "{n}");
                for k in 0..l.index(0).unwrap().len() {
                    l.scan(0, k).unwrap();
                }
                partial += 1;
            }
        }
    }
    assert!(partial > 500, "{partial}");
    // the parts after the scans are not needed for them
    let mut l = open(whole[..end].to_vec()).unwrap();
    assert_eq!(l.losses(0).unwrap().read, 12);
}

#[test]
fn a_damaged_file_loses_the_scan_or_is_refused_with_its_key() {
    let good = run();
    let with = |at: usize, v: &[u8]| {
        let mut b = good.clone();
        b[at..at + v.len()].copy_from_slice(v);
        open(b)
    };
    for (what, at, v) in [
        ("order of the parts", MS_DATA + 0x32, &[0u8; 4]),
        ("no MSData", 38 + 18, b"XXXX"),
        ("no scans", MS_DATA + 0x1E, &[0; 4]),
    ] {
        let e = with(at, v).err().unwrap_or_default();
        assert!(e.contains("err.file.xmsDamaged"), "{what}: {e}");
    }
    assert!(with(0, &[0; 8])
        .err()
        .unwrap()
        .contains("err.file.notThisFormat"));
    let record = RECORDS + RECORD * 5;
    for (what, at, v) in [
        ("place", record + 4, &[0xFF; 4][..]),
        ("time", record + 12, &f64::NAN.to_le_bytes()),
    ] {
        let mut l = with(at, v).unwrap();
        let lost = l.losses(0).unwrap();
        let got = (lost.declared, lost.read, lost.cause);
        assert_eq!(got, (12, 11, SPECTRUM_DAMAGED), "{what}");
        via_session::loses_the_same(|| with(at, v).unwrap());
        assert_eq!(l.index(0).unwrap()[5].id, "scan=7", "{what}");
    }
    // the last number of a scan says it is longer than its bytes: this scan alone cannot be read
    let first = RECORDS + RECORD * (EMPTY + FULL);
    let end = |k: usize| {
        let of =
            |j: usize| u32::from_le_bytes(good[RECORDS + RECORD * j..][..4].try_into().unwrap());
        first + (0..=k).map(|j| of(j) as usize).sum::<usize>()
    };
    let blank = vec![0; end(6) - end(5)];
    for (at, v) in [
        (end(5) - 1, &[0xC0][..]),
        (end(5), &blank),
        (end(5) + 3, &[0; 2]),
    ] {
        let mut l = with(at, v).unwrap();
        let lost = l.losses(0).unwrap();
        assert_eq!((lost.declared, lost.read), (12, 11), "{at}");
        assert_eq!(l.index(0).unwrap().len(), 11);
    }
    // the records of the last two scans left blank
    let mut l = with(RECORDS + RECORD * 10, &[0; 2 * RECORD]).unwrap();
    assert_eq!(l.losses(0).unwrap().read, 10);
    let mut l = with(end(5) - 1, &[0xC0]).unwrap();
    assert_eq!(points(&mut *l, 5), read(3));
}

#[test]
fn a_blank_directory_entry_does_not_hide_the_next_msdata_part() {
    let mut file = run();
    // Keep the original MSData record after the four entries and blank its first slot.
    file.copy_within(38..88, 38 + 4 * 50);
    file[38..46].fill(0);
    let mut reader = open(file).unwrap();
    assert_eq!(reader.index(0).unwrap().len(), EMPTY + FULL);
    assert!(!points(&mut *reader, EMPTY + 4).is_empty());
}
