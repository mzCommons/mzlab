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

/// `sts` with the columns a SELECT SERIES instrument writes: no names, only the codes 0x4d (set mass) and 0x3e (collision energy, with the sign of the mode).
fn sts_by_code(rows: &[(f32, f32)]) -> Vec<u8> {
    let mut b = vec![0u8; 32];
    b[..2].copy_from_slice(&128u16.to_le_bytes());
    b[4..6].copy_from_slice(&8u16.to_le_bytes());
    b[6..8].copy_from_slice(&2u16.to_le_bytes());
    for (code, offset) in [(0x4d_u8, 0_u8), (0x3e, 4)] {
        let mut d = [0u8; 48];
        (d[0], d[2], d[4]) = (code, 3, offset);
        b.extend(d);
    }
    for (mass, ce) in rows {
        b.extend(mass.to_le_bytes());
        b.extend(ce.to_le_bytes());
    }
    b
}

const CYCLIC: &str =
    "MSMSMode\t\t\tMSMS\r\nUsing Auto Trap MS Collision Energy (eV)\t\t\t-7.0000\r\n\
    Using Auto Transfer MS Collision Energy (eV)\t\t\t-20.0000 (Ramping to -40.0000)\r\n";

#[test]
fn a_table_without_names_gives_each_scan_its_own_precursor_and_energy() {
    let mut f = folder_file();
    let method = format!(
        "Function Parameters - Function 1 - TOF MSMS FUNCTION\r\nSet Mass\t\t\t301.2500\r\n{CYCLIC}"
    );
    f.push(("_extern.inf".into(), method.into_bytes()));
    let rows = [(301.25, -7.0), (512.5, -9.0), (0.0, 0.0)];
    f.push(("_FUNC001.STS".into(), sts_by_code(&rows)));
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let index = l.index(0).unwrap().to_vec();
    assert_eq!(index[0].precursore, Some(301.25));
    assert_eq!(index[1].precursore, Some(512.5));
    for (k, want) in [(0, 7.0), (1, 9.0)] {
        let s = l.scan(0, k).unwrap();
        assert_eq!(l.scan_extra(0, k, &s).ce, Some(want));
    }
}

#[test]
fn the_survey_of_a_cyclic_ims_is_ms1() {
    let mut f = folder_file();
    let method = format!("Function Parameters - Function 1 - TOF MS FUNCTION\r\n{CYCLIC}");
    f.push(("_extern.inf".into(), method.into_bytes()));
    let l = mzlab_lettori::open_bare(file_set(f), &Limits::sito());
    let mut l = l.unwrap_or_else(|e| panic!("{}", e.key));
    let first = l.index(0).unwrap()[0].clone();
    assert_eq!((first.livello, first.filtro.as_str()), (1, "function 1 MS"));
    assert_eq!(first.precursore, None);
}
