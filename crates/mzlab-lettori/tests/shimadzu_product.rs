#![cfg(feature = "shimadzu")]
//! A triple-quadrupole `.lcd` whose method has a product-ion scan among its MRM events, on containers built here (invented numbers).
mod common;

use common::shimadzu::lcd_tlm_product;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    let m = Member {
        name: "p.lcd".into(),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    mzlab_lettori::open_bare(FileSet { members: vec![m] }, &Limits::sito()).unwrap()
}

#[test]
fn the_product_ion_scans_of_an_mrm_file_are_ms2_spectra() {
    let mut l = open(lcd_tlm_product(3, 14));
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 3);
    assert_eq!((ix[1].id.as_str(), ix[1].livello), ("scan=4", 2));
    assert_eq!((ix[1].polarita, ix[1].precursore), (-1, Some(300.5)));
    let s = l.scan(0, 1).unwrap();
    assert!(s.profile);
    assert_eq!((s.level, s.precursor), (2, Some(300.5)));
    assert_eq!(s.mz[..4], [49.0, 49.1, 49.2, 49.3]);
    assert_eq!(s.intensity[..5], [0.0, 0.0, 3.0, 43.0, 3.0]);
    assert_eq!(s.intensity.iter().sum::<f32>() as f64, ix[1].tic);
    assert_eq!(l.extra_mzml(&s).window, Some((49.0, 50.0)));
    assert!(l.method(0).unwrap().contains("Product ion scan"));
    // the MRM of the same file is still there and nothing is missing
    let srm = l.chromatograms(0).unwrap();
    let srm = srm.iter().find(|c| c.tipo == ChromKind::Srm).unwrap();
    let srm = l.chromatogram(0, &srm.id).unwrap();
    assert_eq!(srm.intensity, vec![50.0, 52.0, 54.0]);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.cause), (3, 3, ""));
}

/// A scan type no real file has shown is counted, never guessed.
#[test]
fn another_scan_type_is_counted_as_not_decoded() {
    let mut l = open(lcd_tlm_product(3, 9));
    assert!(l.index(0).unwrap().is_empty());
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read), (6, 3));
    assert!(l.method(0).unwrap().contains("3 of 6 records not decoded"));
}
