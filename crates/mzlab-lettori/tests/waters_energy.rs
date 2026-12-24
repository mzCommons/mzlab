#![cfg(feature = "waters")]
//! What the mzML of a Waters MS2 scan says besides its points: the collision energy of its `.STS` row (else the one of the method), the beam-type cell and
//! the scan range of the function.
mod common_waters;
use common_waters::*;
use mzlab_core::mzmlwrite::SpectrumExtra;
use mzlab_core::readers::Limits;

const MSMS: &str = "Function Parameters - Function 1 - TOF MS FUNCTION\r\nMSMSMode\t\t\tMSMS\r\nSet Mass\t\t\t652.4000\r\nCollision Energy (eV)\t\t\t20.0\r\n";
const MS: &str =
    "Function Parameters - Function 1 - TOF MS FUNCTION\r\nCollision Energy (eV)\t\t\t6.0\r\n";

/// A side table with one `f32` channel, "Collision Energy", and a row for each of `values`.
fn sts(values: &[f32]) -> Vec<u8> {
    let mut b = vec![0u8; 32];
    b[..2].copy_from_slice(&80u16.to_le_bytes());
    b[4..6].copy_from_slice(&4u16.to_le_bytes());
    b[6..8].copy_from_slice(&1u16.to_le_bytes());
    let mut d = [0u8; 48];
    d[2] = 3;
    d[6..22].copy_from_slice(b"Collision Energy");
    b.extend(d);
    values.iter().for_each(|v| b.extend(v.to_le_bytes()));
    b
}

fn extra(method: &str, rows: Option<&[f32]>, k: usize) -> SpectrumExtra {
    let mut f = folder_file();
    f.push(("_extern.inf".into(), method.as_bytes().to_vec()));
    if let Some(v) = rows {
        f.push(("_FUNC001.STS".into(), sts(v)));
    }
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let s = l.scan(0, k).unwrap();
    l.scan_extra(0, k, &s)
}

#[test]
fn an_ms2_scan_carries_the_energy_of_its_row() {
    let n = 2;
    for (k, want) in [(0, 25.0), (n - 1, 35.0)] {
        let e = extra(MSMS, Some(&[25.0, 35.0, 45.0]), k);
        assert_eq!(e.ce, Some(want));
        assert!(e.beam);
        assert!(e.window.is_some());
    }
}

#[test]
fn without_a_row_or_with_a_zero_the_energy_is_the_one_of_the_method() {
    assert_eq!(extra(MSMS, None, 0).ce, Some(20.0));
    assert_eq!(extra(MSMS, Some(&[0.0, 0.0, 0.0]), 0).ce, Some(20.0));
    // a value no instrument sets is a damaged row
    assert_eq!(extra(MSMS, Some(&[2.5e9, 35.0, 45.0]), 0).ce, Some(20.0));
}

#[test]
fn a_survey_scan_has_a_range_and_no_fragmentation() {
    let e = extra(MS, Some(&[6.0, 6.0, 6.0]), 0);
    assert_eq!((e.ce, e.beam), (None, false));
    assert!(e.window.is_some());
}
