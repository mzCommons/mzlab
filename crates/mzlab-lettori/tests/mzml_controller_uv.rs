//! The UV spectra of a Thermo run as mzR and Spectra write them: native id of the PDA controller, `ms level` 0 and the wavelengths in the m/z array. They are
//! optical spectra, in a plain mzML and in a compressed one: no scan, TIC or base peak includes them.
#![cfg(feature = "aperti")]

mod common;

use common::*;
use mzlab_core::mzml;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::numpress::Np;
use mzlab_core::wiff::dad::DadData;

const WL: [f64; 5] = [190.0, 250.0, 450.0, 600.0, 800.0];

/// Three mass scans at m/z 200 and, after each, a UV spectrum of 500 units at every wavelength.
fn run(cod: Cod) -> Vec<u8> {
    let spectrum = |index: usize, id: String, terms: &str, rt: f64, x: &[f64], y: &[f64]| {
        format!(
            "<spectrum index=\"{index}\" id=\"{id}\" defaultArrayLength=\"{}\">{terms}<scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></spectrum>\n",
            x.len(),
            array(x, cod, Family::Mz),
            array(y, cod, Family::Intensita),
        )
    };
    let mut s = format!("{HEADER}<spectrumList count=\"6\">\n");
    for k in 0..3 {
        let rt = 0.5 + k as f64 * 0.25;
        let scan = k + 1;
        s += &spectrum(
            2 * k,
            format!("controllerType=0 controllerNumber=1 scan={scan}"),
            "<cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/>",
            rt,
            &[200.0, 300.0],
            &[1000.0, 10.0],
        );
        s += &spectrum(
            2 * k + 1,
            format!("controllerType=4 controllerNumber=1 scan={scan}"),
            "<cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"0\"/><cvParam cvRef=\"MS\" accession=\"MS:1000580\" name=\"MSn spectrum\"/>",
            rt + 0.01,
            &WL,
            &[500.0; 5],
        );
    }
    (s + "</spectrumList></run></mzML></indexedmzML>\n").into_bytes()
}

#[test]
fn a_plain_mzml_counts_them_as_uv_spectra() {
    let bytes = run(Cod::Piano);
    let read = mzml::read(&bytes[..]).unwrap();
    assert_eq!(read.spectra.len(), 3);
    assert!(read.spectra.iter().all(|s| s.level == 1));
    let size = bytes.len() as u64;
    check(
        &Mzml::new(bytes, size)
            .dad()
            .unwrap()
            .expect("the UV spectra"),
    );
}

#[test]
fn a_compressed_mzml_counts_them_as_uv_spectra() {
    let mut l = open(run(Cod::Np {
        intensities: Np::Slof,
        zlib: false,
    }));
    assert_eq!(l.index(0).unwrap().len(), 3);
    for k in 0..3 {
        assert_eq!(l.scan(0, k).unwrap().mz.len(), 2);
    }
    check(&l.dad_data(0).unwrap().expect("the UV spectra"));
}

fn check(dad: &DadData) {
    assert_eq!(dad.time_min.len(), 3);
    assert_eq!(dad.wavelengths_nm.len(), WL.len());
    assert!(dad.matrix_mau.iter().all(|v| (v - 500.0).abs() < 1.0));
}
