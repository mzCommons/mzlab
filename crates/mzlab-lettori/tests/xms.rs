//! The reader of `.xms` files (docs/agenti/varian-xms.md) on runs made in the test: transitions, full scans and every other kind, cut and damaged files. Invented numbers only.
#![cfg(feature = "xms")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_xms;

use common_xms::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED, TRUNCATED};
use reader_text::mzml;

fn open(b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: "day/run1.XMS".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn names(l: &mut dyn Reader) -> Vec<String> {
    let all = l.chromatograms(0).unwrap();
    all.into_iter().map(|c| c.id).collect()
}

#[test]
fn a_run_of_transitions_is_one_chromatogram_each_whatever_segment_measured_it() {
    let f = mrm();
    let mut l = open(f.bytes()).unwrap();
    assert_eq!(l.format().id(), "varian-xms");
    assert_eq!(l.samples()[0].name, "run1.XMS");
    assert!(l.index(0).unwrap().is_empty());
    assert_eq!(
        names(&mut *l),
        [
            "TIC",
            "SRM SIC Q1=300 Q3=150.2 ce=20 polarity=positive",
            "SRM SIC Q1=222 Q3=111 ce=12 polarity=positive",
            "SRM SIC Q1=222 Q3=111 ce=12 polarity=positive transition=2",
            "SRM SIC Q1=410.5 Q3=79 ce=35 polarity=negative",
        ]
    );
    // 6 cycles of three events, then 5 of two: the kept transition is the first event, then the second
    let kept = l
        .chromatogram(0, "SRM SIC Q1=300 Q3=150.2 ce=20 polarity=positive")
        .unwrap();
    let places = (0..6).map(|t| (3 * t, t));
    let places: Vec<(usize, usize)> = places.chain((0..5).map(|t| (18 + 2 * t + 1, t))).collect();
    let time: Vec<f64> = places.iter().map(|p| Run::time(p.0)).collect();
    let y: Vec<f64> = places.iter().map(|p| 100.0 + 10.5 * p.1 as f64).collect();
    assert_eq!((kept.time, kept.intensity), (time, y));
    assert_eq!((kept.q1, kept.q3), (Some(300.0), Some(150.2)));
    // the TIC is the total of each cycle
    let tic = l.chromatogram(0, "TIC").unwrap();
    let total = |events: f64, n: usize| (0..n).map(move |t| events * (100.0 + 10.5 * t as f64));
    let want: Vec<f64> = total(3.0, 6).chain(total(2.0, 5)).collect();
    assert_eq!(tic.intensity, want);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.cause), (28, 28, ""));
}

#[test]
fn a_full_scan_is_a_spectrum_and_a_single_ion_a_chromatogram() {
    let f = full();
    let mut l = open(f.bytes()).unwrap();
    let e = l.index(0).unwrap().to_vec();
    assert_eq!(e.len(), 8);
    let first = (
        e[1].id.as_str(),
        e[1].livello,
        e[1].polarita,
        e[1].filtro.as_str(),
    );
    assert_eq!(first, ("scan=3", 1, 1, "Q1 scan 40-400"));
    let s = l.scan(0, 1).unwrap();
    let want = peaks(&f.segments[0].0[0], 1);
    let got: Vec<(f64, f64)> =
        s.mz.iter()
            .zip(&s.intensity)
            .map(|(m, y)| (*m, f64::from(*y)))
            .collect();
    assert_eq!(got, want);
    assert!(!s.profile);
    assert_eq!(e[1].base_peak, Some(31.0));
    assert_eq!(
        names(&mut *l),
        ["TIC", "BPC", "SIM SIC Q1=207 polarity=positive"]
    );
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!((tic.time.len(), tic.intensity[1]), (8, e[1].tic));
}

#[test]
fn every_other_kind_of_scan_says_what_its_filters_did() {
    let mut l = open(kinds().bytes()).unwrap();
    let e = l.index(0).unwrap().to_vec();
    let got: Vec<_> = e[..4]
        .iter()
        .map(|e| (e.livello, e.precursore, e.filtro.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (2, Some(350.0), "product ion 350 scan 50-360"),
            (2, None, "precursor ion 184.1 scan 100-500"),
            (2, None, "neutral loss 18 scan 100-500"),
            (1, None, "Q3 scan 60-300"),
        ]
    );
    let text = mzml(&mut *l);
    for has in [
        "MS:1000341",
        "MS:1000326",
        "name=\"collision energy\" value=\"25\"",
    ] {
        assert!(text.contains(has), "{has}");
    }
}

#[test]
fn the_mzml_names_the_instrument_the_sample_and_the_source_of_the_ions() {
    let text = mzml(&mut *open(mrm().bytes()).unwrap());
    for has in [
        "MS:1003468",
        "MS:1000073",
        "MS:1000776",
        "accession=\"MS:1000529\" name=\"instrument serial number\" value=\"INV0042\"",
        "Mix 1",
        "2020-01-02T03:04:05Z",
        "id=\"run1\"",
    ] {
        assert!(text.contains(has), "{has}");
    }
    // the vocabulary has no term for the format: none is written, not an empty one
    assert!(!text.contains("accession=\"\""));
    assert!(mzml(&mut *open(full().bytes()).unwrap()).contains("MS:1000389"));
}

#[test]
fn the_method_says_the_settings_of_the_log() {
    let m = open(mrm().bytes()).unwrap().method(0).unwrap();
    for has in [
        "EVOQ LC-TQ Elite",
        "INV0042",
        "Manifold Temperature",
        "41.0 deg C",
        "MSWS 8.2.1",
    ] {
        assert!(m.contains(has), "{has}: {m}");
    }
    assert!(!m.contains("File History"), "{m}");
}

/// Of a file cut at any length: an error with a key, or the scans before the cut with the loss said.
#[test]
fn a_cut_file_gives_the_scans_before_the_cut_and_says_so() {
    for f in [mrm(), full()] {
        let whole = f.bytes();
        let all = f.scans().len();
        let mut partial = 0;
        for n in (0..whole.len()).step_by(7) {
            match open(whole[..n].to_vec()) {
                Err(e) => assert!(e.contains("err.file."), "{n}: {e}"),
                Ok(mut l) => {
                    let lost = l.losses(0).unwrap();
                    assert_eq!((lost.declared, lost.cause), (all, TRUNCATED), "{n}");
                    assert_eq!(l.missing(0), all - lost.read, "{n}");
                    assert!(lost.read < all, "{n}");
                    for k in 0..l.index(0).unwrap().len() {
                        l.scan(0, k).unwrap();
                    }
                    partial += 1;
                }
            }
        }
        assert!(partial > 20, "{partial}");
    }
}

#[test]
fn a_damaged_file_loses_the_scan_or_is_refused_with_its_key() {
    let f = full();
    let good = f.bytes();
    let ms = MS_DATA + f.log.len() * 64;
    let with = |at: usize, v: &[u8]| {
        let mut b = good.clone();
        b[at..at + v.len()].copy_from_slice(v);
        open(b)
    };
    let nan = f64::NAN.to_le_bytes();
    let refused = |r: Result<Box<dyn Reader>, String>| r.err().unwrap_or_default();
    for (what, e) in [
        ("order of the parts", refused(with(ms + 0xA16, &[0; 8]))),
        ("no MSData", refused(with(38 + 50 + 18, b"XX"))),
        ("no scans", refused(with(ms + 0x2E, &[0; 4]))),
    ] {
        assert!(e.contains("err.file.xmsDamaged"), "{what}: {e}");
    }
    // the first bytes are not those of the format: a file of another kind
    assert!(refused(with(0, &[0; 8])).contains("err.file.notThisFormat"));
    // one record is wrong: the others are read
    let records = good.len() - 8 * 31 * 17 - 16 * RECORD;
    for (what, at, v) in [
        ("length", records + RECORD * 2, &[1u8, 0, 0, 0][..]),
        ("place", records + RECORD * 2 + 4, &[0xFF; 4]),
        ("time", records + RECORD * 2 + 16, &nan),
    ] {
        let mut l = with(at, v).unwrap();
        let lost = l.losses(0).unwrap();
        let got = (lost.declared, lost.read, lost.cause);
        assert_eq!(got, (16, 15, SPECTRUM_DAMAGED), "{what}");
        via_session::loses_the_same(|| with(at, v).unwrap());
        assert_eq!(l.index(0).unwrap()[1].id, "scan=5", "{what}");
    }
}
