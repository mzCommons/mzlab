//! The reader of `.uep` packages (docs/agenti/waters-uep.md) on packages made in the test: several injections, the calibration and the lock mass, cut and damaged
//! files. Invented numbers only.
#![cfg(feature = "uep")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_uep;

use common_uep::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: "day/run.UEP".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn whole(all: &[Injection]) -> Box<dyn Reader> {
    open(package(all, Ending::Index)).unwrap()
}

fn header(l: &mut dyn Reader, k: usize, name: &str) -> Option<String> {
    let all = l.scan_header(0, k).unwrap();
    all.into_iter()
        .find(|f| f.name.starts_with(name))
        .map(|f| f.valore)
}

/// The scans of an injection in the order of time, with their function.
fn in_time(i: &Injection) -> Vec<(&Function, &Scan)> {
    let mut all: Vec<(&Function, &Scan)> = i
        .functions
        .iter()
        .flat_map(|f| f.scans.iter().map(move |s| (f, s)))
        .collect();
    all.sort_by(|a, b| a.1.rt.total_cmp(&b.1.rt));
    all
}

/// The correction the table asks for at `rt`.
fn ratio(rt: f64) -> f64 {
    let at = |ppm: f64| 1.0 / (1.0 + ppm * 1e-6);
    at(100.0) + (at(200.0) - at(100.0)) * rt.clamp(0.0, 1.0)
}

fn same_scans(l: &mut dyn Reader, c: usize, want: &Injection) {
    let rows = l.index(c).unwrap().to_vec();
    let want = in_time(want);
    assert_eq!(rows.len(), want.len());
    for (k, (row, (f, s))) in rows.iter().zip(want).enumerate() {
        assert_eq!(row.rt, s.rt);
        assert_eq!(row.livello, 1 + u8::from(f.level == "HIGH"));
        assert_eq!(row.polarita, -1);
        let got = l.scan(c, k).unwrap();
        assert!(got.profile);
        let y = got
            .wide
            .clone()
            .unwrap_or_else(|| got.intensity.iter().map(|&y| f64::from(y)).collect());
        let seen: Vec<(f64, f64)> = got.mz.iter().copied().zip(y).collect();
        let by = if f.lock { 1.0 } else { ratio(s.rt) };
        // the zeros the file leaves out are back beside the peaks
        let full: Vec<_> = seen.iter().filter(|p| p.1 > 0.0).collect();
        assert_eq!(full.len(), s.points.len(), "scan {k}");
        assert!(s.points.is_empty() || seen.len() > full.len());
        for (p, q) in full.iter().zip(&s.points) {
            let mass = mz(f64::from(q.0)) * by;
            assert!((p.0 / mass - 1.0).abs() < 1e-9, "scan {k}: {} {mass}", p.0);
            assert_eq!(p.1, f64::from(q.1));
        }
    }
}

#[test]
fn every_injection_is_a_sample_with_its_scans_in_the_order_of_time() {
    let all = pair();
    let mut l = whole(&all);
    assert_eq!(l.format().id(), "waters-uep");
    let names: Vec<&str> = l.samples().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["First", "Second"]);
    assert_eq!(l.samples()[0].scansioni, 8);
    for c in [1, 0] {
        same_scans(&mut *l, c, &all[1 - c]);
        assert!(!l.losses(c).unwrap().partial());
    }
    assert!(l.index(2).is_err());
    assert!(l.scan(0, 8).is_err());
}

#[test]
fn the_functions_are_named_and_their_energies_shown() {
    let mut l = whole(&[pair().remove(0)]);
    let filters: Vec<String> = l
        .index(0)
        .unwrap()
        .iter()
        .map(|e| e.filtro.clone())
        .collect();
    assert_eq!(
        filters[..3],
        ["function 1 lock mass", "function 2 MSe", "function 3 MSe"]
    );
    assert_eq!(l.index(0).unwrap()[2].id, "function=3 process=0 scan=1");
    let l = &mut *l;
    assert_eq!(header(l, 1, "collision energy").unwrap(), "6");
    assert_eq!(header(l, 2, "collision energy ramp").unwrap(), "20-40");
    assert_eq!(header(l, 0, "role").unwrap(), "lock mass reference");
    assert_eq!(header(l, 0, "lock mass correction"), None);
    assert_eq!(
        header(l, 7, "lock mass correction (UNIFI table)"),
        None,
        "the last scan is of the reference"
    );
    let shown: f64 = header(l, 6, "lock mass correction (UNIFI table)")
        .unwrap()
        .parse()
        .unwrap();
    assert!((shown - (ratio(0.76) - 1.0) * 1e6).abs() < 1e-3, "{shown}");
    let s = l.scan(0, 2).unwrap();
    let x = l.scan_extra(0, 2, &s);
    assert_eq!(
        (x.ce, x.beam, x.window),
        (Some(30.0), true, Some((50.0, 1000.0)))
    );
}

#[test]
fn a_run_without_the_table_is_corrected_with_its_own_reference() {
    let mut one = pair().remove(0);
    one.table.clear();
    // the scans of the reference are summed by three
    let lock = &mut one.functions[0];
    let first = lock.scans[0].clone();
    lock.scans = (0..3)
        .map(|i| Scan {
            rt: f64::from(i) * 0.1,
            ..first.clone()
        })
        .collect();
    let measured = mz(f64::from(place(REFERENCE * 1.0001)));
    let mut l = whole(&[one]);
    let by = (REFERENCE / measured - 1.0) * 1e6;
    let k = l
        .index(0)
        .unwrap()
        .iter()
        .position(|e| e.rt == 0.5)
        .unwrap();
    let shown = header(&mut *l, k, "lock mass correction (measured by mzLab)");
    let shown: f64 = shown.unwrap().parse().unwrap();
    assert!((shown - by).abs() < 0.01, "{shown} {by}");
    assert!(l
        .method(0)
        .unwrap()
        .contains("measures mzLab made on its scans"));
}

#[test]
fn the_correction_can_be_left_out() {
    let one = pair().remove(0);
    let mut on = whole(std::slice::from_ref(&one));
    let mut off = whole(std::slice::from_ref(&one));
    let corrected = on.scan(0, 6).unwrap().mz;
    off.scan(0, 6).unwrap();
    assert!(
        off.leave_lock_mass(0).unwrap(),
        "also after a scan was read"
    );
    let measured = off.scan(0, 6).unwrap().mz;
    let by = ratio(on.index(0).unwrap()[6].rt);
    assert!((by - 1.0).abs() > 1e-6);
    for (a, b) in corrected.iter().zip(&measured) {
        assert!((a / b - by).abs() < 1e-9, "{a} {b}");
    }
    assert_eq!(on.scan(0, 0).unwrap().mz, off.scan(0, 0).unwrap().mz);
    assert_eq!(header(&mut *off, 6, "lock mass correction").unwrap(), "off");
    assert_eq!(header(&mut *off, 0, "lock mass correction"), None);
    assert!(off.method(0).unwrap().contains("turned off by the user"));
    let out = mzml(&mut *off);
    let line = out.lines().find(|l| l.contains("\"lock mass correction\""));
    assert!(line.unwrap().contains("value=\"off\""), "{line:?}");
    assert!(!out.contains("lock mass correction (ppm)"));
    let mut bare = one;
    bare.table.clear();
    bare.functions.remove(0);
    assert!(!whole(&[bare]).leave_lock_mass(0).unwrap());
}

#[test]
fn the_chromatograms_leave_the_reference_out_and_the_pressure_is_in_pascal() {
    let one = pair().remove(0);
    let mut l = whole(std::slice::from_ref(&one));
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(
        ids,
        ["TIC", "BPC", "lock mass function=1 TIC", "Pump pressure"]
    );
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.time, [0.25, 0.26, 0.5, 0.51, 0.75, 0.76]);
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert_eq!(bpc.intensity[2], 90_000.0);
    assert_eq!(l.chromatogram(0, &ids[2]).unwrap().time, [0.0, 1.0]);
    let p = l.chromatogram(0, "Pump pressure").unwrap();
    assert_eq!((p.kind, p.unit.as_str()), (ChromKind::Pressure, "pascal"));
    assert_eq!(p.time, [0.0, 0.5, 1.0]);
    assert!((p.intensity[0] - 689_475.729).abs() < 0.01);
    assert!(l.chromatogram(0, "UV").is_err());
}

#[test]
fn the_document_and_the_mzml_name_the_run_and_the_instrument() {
    let mut l = whole(&pair());
    let doc = l.method(0).unwrap();
    for w in [
        "\"model\":\"Invented QTof\"",
        "\"version\":\"1.9.0\"",
        "\"acquired\":\"2031-02-03T10:00:00\"",
        "\"vial\":\"1:A,1\"",
        "\"flow_mL_min\":0.3",
        "with the 2 measures UNIFI stored",
    ] {
        assert!(doc.contains(w), "{w}: {doc}");
    }
    let out = mzml(&mut *l);
    for w in [
        "MS:1000769",
        "MS:1000073",
        "MS:1000084",
        "collision energy ramp (eV)",
        "lock mass correction (ppm)",
        "id=\"function=3 process=0 scan=1\"",
    ] {
        assert!(out.contains(w), "{w}");
    }
}

#[test]
fn a_cut_package_gives_what_is_before_the_cut_and_says_so() {
    let all = pair();
    let b = package(&all, Ending::Cut);
    let mut l = open(b.clone()).unwrap();
    assert_eq!(l.samples().len(), 2);
    same_scans(&mut *l, 0, &all[1]);
    let n = l.losses(0).unwrap();
    assert_eq!((n.declared, n.read, n.cause), (8, 8, TRUNCATED));
    // the second injection of the file has lost the points of its last function
    let last = package(&all[..1], Ending::Cut).len();
    let full = package(&all, Ending::Index).len();
    assert!(last < full);
    let words = b"<exportStreamMetaData";
    let ends: Vec<usize> = (0..b.len())
        .filter(|&i| b[i..].starts_with(words))
        .collect();
    // streams of an injection: the pressure, two for each function, the table
    let cut = ends[8 + 6] - 1;
    let mut l = open(b[..cut].to_vec()).unwrap();
    assert_eq!(l.samples().len(), 2);
    let rows = l.index(0).unwrap().len();
    let n = l.losses(0).unwrap();
    assert_eq!((rows, n.declared, n.read, n.cause), (5, 8, 5, TRUNCATED));
    assert_eq!(l.index(1).unwrap().len(), 8);
}

#[test]
fn a_damaged_scan_is_an_error_and_the_others_are_read() {
    let one = pair().remove(0);
    let mut b = package(std::slice::from_ref(&one), Ending::Index);
    // the points of the second function start after its rows
    let words = b"<exportStreamMetaData";
    let ends: Vec<usize> = (0..b.len())
        .filter(|&i| b[i..].starts_with(words))
        .collect();
    let close = b"</exportStreamMetaData>";
    let start = (ends[3]..b.len())
        .find(|&i| b[i..].starts_with(close))
        .unwrap()
        + close.len();
    b[start] = 7;
    let mut l = open(b).unwrap();
    let e = l.scan(0, 1).unwrap_err();
    assert_eq!(e.key, "err.file.uepDamaged");
    assert!(l.scan(0, 2).is_ok() && l.scan(0, 3).is_ok());
}

#[test]
fn a_run_with_drift_times_is_refused_by_name() {
    let mut one = pair().remove(0);
    for f in &mut one.functions {
        f.in_block = 200;
    }
    let e = open(package(std::slice::from_ref(&one), Ending::Index))
        .err()
        .unwrap();
    assert!(
        e.contains("err.file.uepChannels") && e.contains("MS_SCANNING_BLOCKED"),
        "{e}"
    );
    // with one function that is read, the others are named in the document
    one.functions[1].in_block = 1;
    let mut l = whole(&[one]);
    assert_eq!(l.index(0).unwrap().len(), 3);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("3: MSe high (MS_SCANNING_BLOCKED)"), "{doc}");
}

#[test]
fn a_file_that_ends_at_any_byte_never_panics() {
    let b = package(&[pair().remove(0)], Ending::Index);
    for n in (0..b.len()).step_by(97) {
        if let Ok(mut l) = open(b[..n].to_vec()) {
            for k in 0..l.index(0).map_or(0, <[_]>::len) {
                let _ = l.scan(0, k);
            }
            let _ = l.method(0);
        }
    }
}
