#![cfg(feature = "waters")]
//! The scans of a triple or single quadrupole: `_extern.inf` gives its functions no title, so the type of the `_FUNCTNS.INF` record says the level, the
//! record holds the precursor of a product ion scan, and the mark of the index row tells peaks from a profile. The same for the untitled functions of a
//! time of flight.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Reader};

const FULL: u8 = 0;
const PRODUCT: u8 = 6;
const SECOND: u8 = 11;
/// The marks of an index row: a scan stored as peaks, a continuum scan.
const PEAKS: u8 = 0x08;
const CONTINUUM: u8 = 0x18;

/// A folder with one scanning function per `(type, set mass)`, all with the scans of function 1 of `folder_file` marked `mark`.
fn folder(functions: &[(u8, f32)], mark: u8, method: &str) -> Vec<(String, Vec<u8>)> {
    let base = folder_file();
    let bytes = |name: &str| base.iter().find(|f| f.0 == name).unwrap().1.clone();
    let mut idx = bytes("_FUNC001.IDX");
    idx.chunks_exact_mut(22).for_each(|r| r[7] = mark);
    let mut list = Vec::new();
    let mut files = vec![("_HEADER.TXT".to_string(), bytes("_HEADER.TXT"))];
    for (i, &(kind, mass)) in functions.iter().enumerate() {
        // bits 5 to 9 are the ion mode: 8 is electrospray positive, 9 negative
        let word = u16::from(kind) | (8 + (i as u16 & 1)) << 5;
        let [a, b] = word.to_le_bytes();
        let mut r = function_record(a, b, 1.0, &[(100.0, 1000.0, 0.5)]);
        r[0x18..0x1C].copy_from_slice(&mass.to_le_bytes());
        list.extend(r);
        files.push((format!("_FUNC{:03}.DAT", i + 1), bytes("_FUNC001.DAT")));
        files.push((format!("_FUNC{:03}.IDX", i + 1), idx.clone()));
    }
    files.push(("_FUNCTNS.INF".into(), list));
    files.push(("_extern.inf".into(), method.as_bytes().to_vec()));
    files
}

fn open(files: Vec<(String, Vec<u8>)>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(files), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
}

/// The scans at the first time: (level, precursor, filter, polarity), one per function.
fn first(l: &mut dyn Reader) -> Vec<(u8, Option<f64>, String, i8)> {
    let v = l.index(0).unwrap().iter().filter(|s| s.rt == 0.5);
    v.map(|s| (s.livello, s.precursore, s.filtro.clone(), s.polarita))
        .collect()
}

#[test]
fn a_product_ion_function_is_ms2_with_the_precursor_of_its_record() {
    let method = "Instrument Parameters - Function 1:\r\nPolarity\tES+\r\nCollision\t25\t26\r\n\r\n\
Instrument Parameters - Function 2:\r\nMS Mode Collision Energy\t3.00\r\nMSMS Mode Collision Energy\t35.00\r\n";
    let mut l = open(folder(&[(PRODUCT, 320.5), (PRODUCT, 410.1)], PEAKS, method));
    let want = [
        (2, Some(320.5), "function 1 MS/MS".to_string(), 1),
        (2, Some(410.1), "function 2 MS/MS".to_string(), -1),
    ];
    assert_eq!(first(l.as_mut()), want);
    for (k, ce) in [(0, 25.0), (1, 35.0)] {
        let s = l.scan(0, k).unwrap();
        let e = l.scan_extra(0, k, &s);
        assert_eq!(
            (s.level, s.precursor, e.ce, e.beam),
            (2, want[k].1, Some(ce), true)
        );
    }
}

#[test]
fn a_product_ion_function_without_a_mass_has_no_precursor() {
    for mass in [0.0, f32::NAN, -1.0] {
        let mut l = open(folder(&[(PRODUCT, mass)], PEAKS, ""));
        assert_eq!(first(l.as_mut())[0].1, None);
    }
}

#[test]
fn full_scans_of_the_two_polarities_are_both_ms1() {
    // the record of a full scan holds something else where a product ion scan has its mass
    let mut l = open(folder(&[(FULL, 0.5), (FULL, 0.5)], PEAKS, ""));
    let want = [
        (1, None, "function 1 MS".to_string(), 1),
        (1, None, "function 2 MS".to_string(), -1),
    ];
    assert_eq!(first(l.as_mut()), want);
    // «MS2 Scan»: the second quadrupole scans, the first one selects nothing
    let mut l = open(folder(&[(SECOND, 50.0), (SECOND, 50.0)], PEAKS, ""));
    assert_eq!(first(l.as_mut()), want);
}

/// The levels of the functions of a time of flight without titles, whose polarity alternates, on the instrument `model`.
fn flight_levels(functions: usize, model: &str) -> Vec<u8> {
    const TOF_MS: u8 = 18;
    let mut files = folder(&vec![(TOF_MS, 0.0); functions], CONTINUUM, "");
    let header = &mut files.iter_mut().find(|f| f.0 == "_HEADER.TXT").unwrap().1;
    *header = format!("$$ Instrument: {model}\r\n").into_bytes();
    first(open(files).as_mut()).iter().map(|s| s.0).collect()
}

#[test]
fn the_first_untitled_function_of_each_polarity_is_ms1() {
    assert_eq!(flight_levels(2, "Q-Tof Premier"), [1, 1]);
    assert_eq!(flight_levels(4, "Q-Tof Premier"), [1, 1, 2, 2]);
}

#[test]
fn an_lct_has_no_ms2() {
    assert_eq!(flight_levels(4, "LCT Premier"), [1; 4]);
}

#[test]
fn the_title_of_a_function_wins_over_its_type() {
    let method = "Function Parameters - Function 1 - TOF MS FUNCTION\r\n";
    let mut l = open(folder(&[(PRODUCT, 320.5)], CONTINUUM, method));
    assert_eq!(
        first(l.as_mut())[0],
        (1, None, "function 1 MS".to_string(), 1)
    );
}

/// The `Cal Function` line of a quadrupole ends in `T0`: a polynomial of the m/z itself, where a time of flight has one of its square root (`T1`).
#[test]
fn the_calibration_of_a_quadrupole_is_a_polynomial_of_the_mz() {
    let raw = [150.0, 300.25, 450.5];
    let poly = |x: f64| 0.05 + 0.999 * x + 2e-6 * x * x;
    let same = |x: f64| x;
    let cases: [(&str, &dyn Fn(f64) -> f64); 4] = [
        ("0.05,0.999,2e-6,T0", &poly),
        ("0,1,T0", &same),
        ("0.0,T0", &same),
        (",T0", &same),
    ];
    for (line, want) in cases {
        let mut files = folder(&[(FULL, 0.0)], PEAKS, "");
        let text = files.iter_mut().find(|f| f.0 == "_HEADER.TXT").unwrap();
        text.1 = String::from_utf8_lossy(&text.1)
            .replace("0,1,T1", line)
            .into();
        let mz = open(files).scan(0, 0).unwrap().mz;
        let near = mz.iter().zip(raw).all(|(&m, r)| (m - want(r)).abs() < 1e-5);
        assert!(mz.len() == 3 && near, "{line}: {mz:?}");
    }
}

#[test]
fn the_mark_of_the_row_tells_peaks_from_a_profile() {
    // a converter writes no mark: the record width decides, as before
    for (mark, profile) in [(PEAKS, false), (CONTINUUM, true), (0, true)] {
        let mut l = open(folder(&[(FULL, 0.0)], mark, ""));
        assert_eq!(l.scan(0, 0).unwrap().profile, profile, "mark {mark:#x}");
    }
}
