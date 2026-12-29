//! The reader of labelled text files, `.jpf` and JCAMP-DX (docs/agenti/jcamp.md), on files made in the test: profiles, libraries, scans with their time, cut and damaged files. Invented numbers only.
#![cfg(feature = "jcamp")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_jcamp;

use common_jcamp::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(name: &str, b: impl Into<Vec<u8>>) -> Result<Box<dyn Reader>, String> {
    let b = b.into();
    let fs = FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn points(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(0, k).unwrap();
    let pairs = s.mz.iter().zip(&s.intensity);
    pairs.map(|(m, y)| (*m, f64::from(*y))).collect()
}

#[test]
fn a_jsp_is_read_like_a_jpf_and_a_web_page_is_named() {
    let mut l = open("day/a.jsp", jpf()).unwrap();
    assert_eq!(
        (l.format().id(), points(&mut *l, 0).len()),
        ("jcamp", profile().len())
    );
    let page = b"\xef\xbb\xbf\n<%@ page language=\"java\" %><html></html>".to_vec();
    let e = open("web/index.jsp", page).err().unwrap();
    assert!(e.contains("err.file.notMass"), "{e}");
}

/// A mass spectrum with this in place of its points.
fn one(points: &str) -> String {
    format!("##TITLE=x\n##JCAMP-DX=5\n##DATA TYPE=MASS SPECTRUM\n{points}")
}

#[test]
fn a_jpf_is_one_profile_with_its_time_and_its_instrument() {
    let mut l = open("day/a.JPF", jpf()).unwrap();
    assert_eq!(l.format().id(), "jcamp");
    assert_eq!(l.samples()[0].name, "a.JPF");
    let e = l.index(0).unwrap().to_vec();
    let got = (e.len(), e[0].id.as_str(), e[0].rt, e[0].polarita);
    assert_eq!(got, (1, "scan=1", 7.5, 1));
    assert_eq!(e[0].base_peak, Some(2000.0));
    for (got, want) in points(&mut *l, 0).iter().zip(profile()) {
        assert!((got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-3);
    }
    assert!(l.scan(0, 0).unwrap().profile);
    let text = mzml(&mut *l);
    for has in [
        "MS:1003453",
        "JMS-T999",
        "MS:1003974",
        "MS:1000258",
        "MS:1000084",
        "MS:1000128",
        "Mix 1",
        "2020-01-02T03:04:00",
    ] {
        assert!(text.contains(has), "{has}");
    }
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.cause), (1, 1, ""));
}

#[test]
fn a_library_is_one_spectrum_for_each_block_in_order_of_mass() {
    let mut l = open("lib.jdx", library()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), LIBRARY);
    for k in 0..LIBRARY {
        assert_eq!(points(&mut *l, k), peaks(k));
        assert!(!l.scan(0, k).unwrap().profile);
        // each keeps its own labels
        let labels = l.scan_header(0, k).unwrap();
        let has = |name: &str, v: String| labels.iter().any(|f| f.name == name && f.valore == v);
        assert!(has("TITLE", format!("Invented {k}")));
        assert!(has("MOLFORM", format!("C{k}")));
    }
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.read, lost.no_times), (LIBRARY, true));
    // no time is made up, and the name of the compound is in the file
    let text = mzml(&mut *l);
    assert!(!text.contains("MS:1000016"));
    assert!(text.contains("Invented 3"));
    assert!(!text.contains("a comment"));
}

#[test]
fn the_scans_of_a_run_have_their_seconds_and_the_factors() {
    let mut l = open("run.dx", series()).unwrap();
    let e = l.index(0).unwrap().to_vec();
    let times: Vec<f64> = e.iter().map(|e| e.rt).collect();
    assert_eq!(times, [0.5, 1.0, 1.5, 2.0]);
    assert!(e.iter().all(|e| e.polarita == -1));
    let got = points(&mut *l, 3);
    assert!((got[0].0 - 100.0).abs() < 1e-9 && (got[1].0 - 200.3).abs() < 1e-9);
    assert_eq!((got[0].1, got[1].1), (206.0, 10.0));
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!((tic.time, tic.intensity[0]), (times, 210.0));
}

#[test]
fn a_page_of_ntuples_has_the_time_of_its_page() {
    let t = "##TITLE=x\n##JCAMP-DX=5\n##DATA TYPE=MASS SPECTRUM\n##NTUPLES=MASS SPECTRUM\n##UNITS=M/Z, COUNTS, MIN\n\
             ##PAGE=T=1.5\n##NPOINTS=1\n##DATA TABLE=(XY..XY), PEAKS\n50,1\n##PAGE=T=2.5\n##NPOINTS=1\n##DATA TABLE=(XY..XY), PEAKS\n60,2\n##END NTUPLES=x\n##END=\n";
    let mut l = open("p.jdx", t).unwrap();
    let times: Vec<f64> = l.index(0).unwrap().iter().map(|e| e.rt).collect();
    assert_eq!(times, [1.5, 2.5]);
    assert_eq!(points(&mut *l, 1), [(60.0, 2.0)]);
}

#[test]
fn a_file_with_no_mass_spectrum_says_why() {
    let nmr =
        "##TITLE=x\n##JCAMP-DX=5\n##DATA TYPE=NMR SPECTRUM\n##XYDATA=(X++(Y..Y))\n1 2 3\n##END=\n";
    let e = open("n.jdx", nmr).err().unwrap();
    assert!(e.contains("err.file.notMass"), "{e}");
    assert!(e.contains("NMR SPECTRUM"), "{e}");
    for (what, t) in [
        (
            "packed points",
            one("##XYDATA=(X++(Y..Y))\n1 2 3\n##END=\n"),
        ),
        ("no points", one("##PEAK TABLE=(XY..XY)\n##END=\n")),
        ("no block", one("")),
        (
            "a factor of zero",
            one("##XFACTOR=0\n##PEAK TABLE=(XY..XY)\n1,2\n"),
        ),
    ] {
        let e = open("d.jdx", t).err().unwrap_or_default();
        assert!(
            e.contains("err.file.exchangeDamaged") && e.contains("d.jdx"),
            "{what}: {e}"
        );
    }
    // `.dx` names other files too
    let e = open("x.dx", *b"object 1 class array").err().unwrap();
    assert!(e.contains("err.file.not"), "{e}");
}

/// Of a file cut at any length: an error with a key, or the points before the cut with the loss said.
#[test]
fn a_cut_file_gives_what_comes_before_the_cut() {
    let whole = jpf();
    let first = whole.windows(7).position(|w| w == b"##DATA=").unwrap();
    let end = whole.windows(6).position(|w| w == b"##END=").unwrap();
    let mut partial = 0;
    for n in 0..end {
        match open("a.jpf", &whole[..n]) {
            Err(e) => assert!(e.contains("err.file."), "{n}: {e}"),
            Ok(mut l) => {
                assert!(n > first, "{n}");
                let got = points(&mut *l, 0).len();
                let lost = l.losses(0).unwrap();
                if got < profile().len() {
                    let told = (lost.declared, lost.read, lost.cause);
                    assert_eq!(told, (1, 0, TRUNCATED), "{n}");
                    partial += 1;
                }
            }
        }
    }
    assert!(partial > 100, "{partial}");
}

/// A block ends with `##END=`. Cut, or filled with zeros, between two spectra, the last one read is counted; a program that never writes `##END=` is not a cut file.
#[test]
fn a_file_that_ends_inside_a_block_is_told() {
    let lost = |t: Vec<u8>| open("lib.jdx", t).unwrap().losses(0).unwrap();
    let whole = library();
    assert!(!lost(whole.clone()).partial());
    let last = whole.windows(6).rposition(|w| w == b"##END=").unwrap();
    let mut blank = whole.clone();
    blank[last..].fill(0);
    for t in [whole[..last].to_vec(), blank] {
        let told = lost(t);
        assert_eq!((told.lost(), told.cause), (1, TRUNCATED));
    }
    let never = String::from_utf8(whole).unwrap().replace("##END=", "");
    assert!(!lost(never.into_bytes()).partial());
    let points = "##NPOINTS=2\n##PEAK TABLE=(XY..XY)\n50,1 60,2\n";
    assert!(!lost(one(points).into_bytes()).partial());
    let points = points.replace("##NPOINTS=2\n", "");
    assert!(lost(one(&points).into_bytes()).partial());
}

#[test]
fn a_word_among_the_points_ends_that_spectrum_only() {
    let t = String::from_utf8(library()).unwrap();
    let t = t.replacen("50,10", "50,x", 1);
    let mut l = open("lib.jdx", t).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read), (LIBRARY, LIBRARY - 1));
    assert_eq!(points(&mut *l, 1), peaks(1));
}
