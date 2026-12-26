//! The optical (DAD / PDA) spectra of the files the mzML reader of the modules takes: mzPeak (`wavelength_spectra_*`) and an mzML whose arrays are numpress or zstd. The engine reads
//! those of a plain mzML itself (`mzml_dad`); here the matrix has to be the same, and it has to be in the mzML we write.
#![cfg(all(feature = "mzpeak", feature = "aperti"))]

mod common;
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

use common::{array, file_set, mzml_di, scans, Cod, Family};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::mzmlwrite::Options;
use mzlab_core::numpress::Np;
use mzlab_core::readers::{Limits, Reader};
use mzlab_core::readers_mzml::Conversion;
use mzlab_core::wiff::dad::DadData;

const UV: &[u8] = include_bytes!("data/mzpeak/synth_uv.mzpeak");
const NO_UV: &[u8] = include_bytes!("data/mzpeak/synth_point.mzpeak");

fn open(name: &str, b: &[u8]) -> Box<dyn Reader> {
    mzlab_lettori::open(file_set(name, b.to_vec()), &Limits::sito()).unwrap()
}

/// The matrix of `tests/mzpeak_fixtures.py`: a band at 260 nm on a sloping baseline.
fn absorbance(row: usize, k: usize) -> f64 {
    [0.0, 8.0, 40.0, 16.0, 4.0][row] * [0.25, 0.5, 1.0, 0.5, 0.125][k] + 0.5 * k as f64
}

fn check(d: &DadData, tolerance: f64) {
    assert_eq!(d.wavelengths_nm, [240.0, 250.0, 260.0, 270.0, 280.0]);
    assert_eq!(d.time_min, [0.05, 0.15, 0.25, 0.35, 0.45]);
    assert_eq!(d.matrix_mau.len(), 25);
    for (i, v) in d.matrix_mau.iter().enumerate() {
        let want = absorbance(i / 5, i % 5);
        assert!((f64::from(*v) - want).abs() <= tolerance, "{i}: {v} {want}");
    }
}

/// The mzML of the reader, with its optical matrix or without.
fn written(l: &mut dyn Reader, dad: bool) -> Vec<u8> {
    let c = Conversion {
        steps: Some(&[]),
        opz: Options {
            dad,
            ..Options::default()
        },
        ..Conversion::default()
    };
    c.write(l, 0, Vec::new(), &mut |_, _| {}).unwrap()
}

#[test]
fn the_uv_spectra_of_an_mzpeak_are_a_matrix_and_not_scans() {
    let mut l = open("run.mzpeak", UV);
    assert_eq!(l.samples()[0].scansioni, 4);
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (4, 0));
    check(&l.dad_data(0).unwrap().unwrap(), 0.0);
}

#[test]
fn the_uv_views_answer_for_an_mzpeak() {
    let mut l = open("run.mzpeak", UV);
    let s = l.dad_spectrum(0, 0.2, 0.3).unwrap().unwrap();
    assert!(s.contains("240.00") && s.contains("280.00"), "{s}");
    assert!(l.dad_wavelength(0, 259.0, 261.0).unwrap().is_some());
    assert!(l.dad_map(0).unwrap().is_some());
    assert!(l.dad_spectrum(1, 0.2, 0.3).is_err(), "there is one sample");
}

#[test]
fn an_mzpeak_without_uv_spectra_has_no_matrix() {
    let mut l = open("run.mzpeak", NO_UV);
    assert!(l.dad_data(0).unwrap().is_none());
    assert!(l.dad_map(0).unwrap().is_none());
    assert_eq!(written(&mut *l, true), written(&mut *l, false));
}

#[test]
fn the_uv_spectra_are_in_the_mzml_we_write_and_the_scans_do_not_change() {
    let mut l = open("run.mzpeak", UV);
    let b = written(&mut *l, true);
    let n = b.len() as u64;
    check(&Mzml::new(b.clone(), n).dad().unwrap().unwrap(), 0.0);
    let scan = |b: &[u8]| {
        let mut v = Vec::new();
        for s in mzlab_core::mzml::read(b).unwrap().spectra {
            v.push((s.id, s.mz, s.intensity));
        }
        v
    };
    let mut plain = open("run.mzpeak", NO_UV);
    let twin = scan(&written(&mut *plain, false));
    assert_eq!(twin.len(), 4);
    assert_eq!(scan(&b), twin);
    assert_eq!(scan(&written(&mut *l, false)), twin);
}

/// The mzML of `common`, its arrays coded as `cod`, with five optical spectra after the scans; `grouped`: their term stands in a param group.
fn mzml_with_uv(cod: Cod, grouped: bool) -> Vec<u8> {
    let term = "<cvParam cvRef=\"MS\" accession=\"MS:1000804\" name=\"electromagnetic radiation spectrum\"/>";
    let nm: Vec<f64> = (0..5).map(|k| 240.0 + 10.0 * f64::from(k)).collect();
    let mut uv = String::new();
    for row in 0..5 {
        let y: Vec<f64> = (0..5).map(|k| absorbance(row, k)).collect();
        let said = if grouped {
            "<referenceableParamGroupRef ref=\"UV\"/>"
        } else {
            term
        };
        let wl = array(&nm, cod, Family::Mz).replace("MS:1000514", "MS:1000617");
        uv += &format!(
            "<spectrum index=\"{}\" id=\"uv={row}\" defaultArrayLength=\"5\">{said}<scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList><binaryDataArrayList count=\"2\">{wl}{}</binaryDataArrayList></spectrum>\n",
            6 + row,
            [0.05, 0.15, 0.25, 0.35, 0.45][row],
            array(&y, cod, Family::Intensita),
        );
    }
    let s = String::from_utf8(mzml_di(&scans(), cod, None)).unwrap();
    let groups = "<referenceableParamGroupList count=\"1\">";
    s.replace("</spectrumList>", &format!("{uv}</spectrumList>"))
        .replace("<spectrumList count=\"6\">", "<spectrumList count=\"11\">")
        .replace(groups, &format!("<referenceableParamGroupList count=\"2\"><referenceableParamGroup id=\"UV\">{term}</referenceableParamGroup>"))
        .into_bytes()
}

#[test]
fn the_uv_spectra_of_a_numpress_or_zstd_mzml_are_read() {
    let np = Cod::Np {
        intensities: Np::Linear,
        zlib: true,
    };
    for (cod, grouped) in [(np, false), (np, true), (Cod::Zstd, false)] {
        let mut l = open("run.mzML", &mzml_with_uv(cod, grouped));
        assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (6, 0));
        check(&l.dad_data(0).unwrap().unwrap(), 1e-3);
    }
}

/// The official example with a DAD, in the private data repository (`MZLAB_DATI`) or in `MZPEAK_EXAMPLES`.
#[test]
fn the_official_example_has_its_uv_spectra() {
    let dir = std::env::var_os("MZPEAK_EXAMPLES")
        .map(Into::into)
        .or_else(|| dati_percorsi::path("dati/formati/aperti/mzPeak_ufficiali_psi"));
    let Some(dir) = dir else {
        eprintln!("SKIP uv_spectra: no official examples (MZLAB_DATI or MZPEAK_EXAMPLES)");
        return;
    };
    let b = std::fs::read(dir.join("has_uv.mzpeak")).unwrap();
    let mut l = open("has_uv.mzpeak", &b);
    let d = l.dad_data(0).unwrap().unwrap();
    let (nt, nl) = (d.time_min.len(), d.wavelengths_nm.len());
    assert!(nt > l.index(0).unwrap().len() && nl > 50);
    assert_eq!(d.matrix_mau.len(), nt * nl);
    assert!(d.time_min.windows(2).all(|w| w[0] < w[1]));
    let file = written(&mut *l, true);
    let n = file.len() as u64;
    let again = Mzml::new(file, n).dad().unwrap().unwrap();
    assert_eq!(again.matrix_mau, d.matrix_mau);
    assert_eq!(again.time_min, d.time_min);
}

#[test]
fn a_file_with_no_total_trace_gets_the_sum_of_its_spectra() {
    let want: Vec<f64> = (0..5)
        .map(|row| (0..5).map(|k| absorbance(row, k)).sum())
        .collect();
    let coded = mzml_with_uv(Cod::Zstd, false);
    for (name, b) in [("run.mzpeak", UV), ("run.mzML", &coded[..])] {
        let mut l = open(name, b);
        let traces = l.chromatograms(0).unwrap();
        let uv: Vec<_> = traces.iter().filter(|c| c.id == "TWC").collect();
        assert_eq!(uv.len(), 1, "{name}");
        let t = l.chromatogram(0, "TWC").unwrap();
        assert_eq!(t.time, [0.05, 0.15, 0.25, 0.35, 0.45], "{name}");
        for (y, w) in t.intensity.iter().zip(&want) {
            assert!((y - w).abs() < 0.01, "{name}: {y} {w}");
        }
        let d = l.dad_data(0).unwrap().unwrap();
        assert!(
            d.twc_mau.is_empty(),
            "{name}: the trace is no trace of the file"
        );
    }
}
