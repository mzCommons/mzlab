//! The module `aperti` reads an mzML with MS-Numpress arrays (docs/agenti/readers-open.md): files built here with the encoders of `mzlab_core::numpress`, hostile ones, and (with the
//! private data repository, `MZLAB_DATI`) the numpress files of OpenMS and pymzML. Without it the real-data tests are skipped.
#![cfg(feature = "aperti")]
#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

mod common;

use common::*;
use mzlab_core::mzml;
use mzlab_core::numpress::{self, Np};
use mzlab_core::readers::Limits;

#[test]
fn every_codec_opens_and_round_trips_within_its_precision() {
    let scan = scans();
    for (intensities, z) in [
        (Np::Slof, false),
        (Np::Slof, true),
        (Np::Pic, false),
        (Np::Pic, true),
    ] {
        let mut l = open(mzml_di(
            &scan,
            Cod::Np {
                intensities,
                zlib: z,
            },
            None,
        ));
        assert_eq!(l.samples()[0].scansioni, scan.len());
        for (k, x) in scan.iter().enumerate() {
            let s = l.scan(0, k).unwrap();
            assert_eq!(s.mz.len(), x.mz.len());
            let fp = numpress::linear_fixed_point(&x.mz);
            for (a, b) in s.mz.iter().zip(&x.mz) {
                assert!((a - b).abs() <= 0.5 / fp + 1e-9, "mz {a} {b}");
            }
            for i in 0..s.mz.len() {
                let (a, b) = (s.intensity_f64(i), x.intensities[i]);
                let tol = match intensities {
                    Np::Pic => 0.5,
                    Np::Slof => {
                        (b + 1.0) * ((0.5 / numpress::slof_fixed_point(&x.intensities)).exp() - 1.0)
                            + 1e-6
                    }
                    Np::Linear => 0.5 / numpress::linear_fixed_point(&x.intensities) + 1e-6,
                };
                assert!(
                    (a - b).abs() <= tol,
                    "{intensities:?} {z} intensity {a} {b}"
                );
            }
            assert_eq!(s.level, x.level);
            assert_eq!(s.precursor, x.precursor);
            assert!((s.rt - x.rt_min).abs() < 1e-9);
        }
    }
}

#[test]
fn the_index_gives_level_precursor_tic_without_reading_peaks() {
    let scan = scans();
    let mut l = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Slof,
            zlib: false,
        },
        None,
    ));
    let ind = l.index(0).unwrap();
    assert_eq!(ind.len(), scan.len());
    for (v, x) in ind.iter().zip(&scan) {
        assert_eq!(v.livello, x.level);
        assert_eq!(v.precursore, x.precursor);
        assert_eq!(v.polarita, 1);
        assert!((v.tic - x.intensities.iter().sum::<f64>()).abs() < 1e-6);
        assert!(v.id.starts_with("controllerType=0"));
        assert!(v.position.is_some_and(|p| p.length > 0));
    }
}

#[test]
fn rewritten_as_zlib_mzml_without_numpress_equals_its_twin() {
    let scan = scans();
    let mut np = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Slof,
            zlib: true,
        },
        None,
    ));
    let written = written_mzml(&mut np);
    let text = String::from_utf8_lossy(&written).to_string();
    for a in [
        "MS:1002312",
        "MS:1002313",
        "MS:1002314",
        "MS:1002746",
        "MS:1002747",
        "MS:1002748",
    ] {
        assert!(!text.contains(a), "{a} still in the output");
    }
    let run = mzml::read(&written[..]).unwrap();
    let twin = mzml::read(&mzml_di(&scan, Cod::Piano, None)[..]).unwrap();
    assert_eq!(run.spectra.len(), twin.spectra.len());
    for (a, b) in run.spectra.iter().zip(&twin.spectra) {
        assert_eq!(
            (a.level, a.polarity, a.precursor, a.profile),
            (b.level, b.polarity, b.precursor, b.profile)
        );
        assert_eq!(a.id, b.id);
        assert!((a.rt - b.rt).abs() < 1e-9);
        assert_eq!(a.mz.len(), b.mz.len());
        for i in 0..a.mz.len() {
            assert!((a.mz[i] - b.mz[i]).abs() < 1e-4);
            let (x, y) = (a.intensity_f64(i), b.intensity_f64(i));
            assert!((x - y).abs() <= y * 1e-3 + 1e-3, "{x} {y}");
        }
    }
    // the TIC chromatogram is decoded too (numpress arrays after the spectra)
    assert_eq!(run.chromatograms.len(), 1);
    assert_eq!(run.chromatograms[0].time.len(), scan.len());
    // the scan window and the collision energy of the MS2 survive
    assert!(text.contains("scan window lower limit"));
    let energy = r#"accession="MS:1000045" name="collision energy""#;
    assert!(text.contains(energy), "a term of the activation");
}

#[test]
fn the_original_header_stays_and_mzlab_writes() {
    let scan = scans();
    let mut np = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Slof,
            zlib: false,
        },
        None,
    ));
    let t = String::from_utf8_lossy(&written_mzml(&mut np)).to_string();
    assert!(t.contains("MS:1001911"), "instrument model");
    assert!(t.contains("SN-4711"), "serial number");
    assert!(
        t.contains("campione.raw") && t.contains("0123456789abcdef0123456789abcdef01234567"),
        "source and SHA-1"
    );
    assert!(t.contains("MS:1000563"), "source format");
    assert!(
        t.contains("ProteoWizard software") && t.contains("3.0.1"),
        "original software"
    );
    assert!(t.contains("startTimeStamp=\"2024-03-05T10:11:12Z\""));
    assert!(
        t.contains("electrospray ionization")
            && t.contains("orbitrap")
            && t.contains("inductive detector")
    );
    assert!(
        t.contains("<software id=\"mzlab\"") && t.contains("mzLab"),
        "mzLab as the converter"
    );
    assert!(
        !t.contains("mzLab method/1"),
        "no document when the original had none"
    );
}

#[test]
fn the_method_repeats_only_if_the_mzml_carries_it() {
    let scan = scans();
    let doc = "{\"schema\":\"method/1\",\"instrument\":{\"model\":\"x\"}}";
    let mut con = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Pic,
            zlib: false,
        },
        Some(doc),
    ));
    assert_eq!(con.method(0).unwrap(), doc);
    let t = String::from_utf8_lossy(&written_mzml(&mut con)).to_string();
    assert!(t.contains("mzLab method/1"));
    let mut without = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Pic,
            zlib: false,
        },
        None,
    ));
    assert_eq!(without.method(0).unwrap(), "{}");
}

#[test]
fn an_mzml_without_numpress_or_another_file_is_not_its_own() {
    let scan = scans();
    let flat = mzml_di(&scan, Cod::Piano, None);
    assert_eq!(error(flat), "err.file.notAccepted");
    assert_eq!(
        error(b"<?xml version=\"1.0\"?><x/>".to_vec()),
        "err.file.notAccepted"
    );
    assert_eq!(error(vec![0xAB; 4096]), "err.file.notAccepted");
}

#[test]
fn numpress_chromatograms_are_read() {
    let scan = scans();
    let mut l = open(mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Linear,
            zlib: false,
        },
        None,
    ));
    let v = l.chromatograms(0).unwrap();
    assert_eq!(v.len(), 1);
    let c = l.chromatogram(0, &v[0].id).unwrap();
    assert_eq!(c.time.len(), scan.len());
    assert!((c.time[1] - 0.75).abs() < 1e-3);
}

/// `convert.mzml` form (`indexedmzML`): reading it back gives the same scans as reading the plain mzML written from the same reader.
#[test]
fn the_indexed_mzml_of_the_convert_step_reads_back_like_the_plain_one() {
    use mzlab_core::mzmlwrite::Options;
    use mzlab_core::readers_mzml;
    let mut src = open(mzml_di(
        &scans(),
        Cod::Np {
            intensities: Np::Slof,
            zlib: true,
        },
        None,
    ));
    // this module opens an mzML only when it holds numpress arrays
    let np = Options {
        numpress: true,
        ..Options::default()
    };
    let plain = readers_mzml::write_with(&mut *src, 0, Vec::new(), &mut |_, _| {}, np).unwrap();
    let indexed =
        readers_mzml::write_indexed(&mut *src, 0, Vec::new(), &mut |_, _| {}, np, &[]).unwrap();
    assert!(
        indexed.starts_with(b"<?xml") && String::from_utf8_lossy(&indexed).contains("<indexedmzML")
    );
    let (mut a, mut b) = (open(plain), open(indexed));
    assert_eq!(a.index(0).unwrap().len(), b.index(0).unwrap().len());
    for k in 0..a.index(0).unwrap().len() {
        let (x, y) = (a.scan(0, k).unwrap(), b.scan(0, k).unwrap());
        assert!(x.mz == y.mz && x.intensity == y.intensity && x.rt == y.rt && x.id == y.id);
    }
}

/// A numpress mzML cut in the middle of the spectrum list opens with the spectra it holds, and `mancanti` counts those the run header declared.
#[test]
fn a_truncated_numpress_declares_the_missing_spectra() {
    let scan = scans();
    let cod = Cod::Np {
        intensities: Np::Slof,
        zlib: false,
    };
    let b = mzml_di(&scan, cod, None);
    let mut whole = mzlab_lettori::open(file_set("a.mzML", b.clone()), &Limits::sito()).unwrap();
    assert_eq!(whole.missing(0), 0);
    let mut l = mzlab_lettori::open(
        file_set("a.mzML", b[..b.len() * 3 / 4].to_vec()),
        &Limits::sito(),
    )
    .unwrap();
    let ha = l.samples()[0].scansioni;
    assert!(ha > 0 && ha < scan.len(), "{ha} of {}", scan.len());
    assert_eq!(ha + l.missing(0), scan.len());
}

/// `mzml_di` with two SIM ions after the TIC, in msconvert's spelling (`SIM SIC Q1=…`, listed by the header with the SRM transitions) and in ours
/// (`SIC <m/z>`), whose arrays are those of the TIC.
fn with_sim_ions(scan: &[Scan], cod: Cod) -> Vec<u8> {
    let text = String::from_utf8(mzml_di(scan, cod, None)).unwrap();
    let (open, close) = ("<binaryDataArrayList count=\"2\">", "</chromatogram>");
    let tic = &text[text.find("<chromatogram index=\"0\"").unwrap()..];
    let arrays = &tic[tic.find(open).unwrap()..tic.find(close).unwrap()];
    let ions = [
        (
            "SIM SIC Q1=300 sample=1 period=1 experiment=1 transition=0",
            "MS:1001472\" name=\"selected ion monitoring chromatogram",
        ),
        (
            "SIC 301",
            "MS:1000627\" name=\"selected ion current chromatogram",
        ),
    ];
    let mut more = String::new();
    for (i, (id, cv)) in ions.iter().enumerate() {
        more += &format!(
            "<chromatogram index=\"{}\" id=\"{id}\" defaultArrayLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"{cv}\"/>{arrays}{close}\n",
            i + 1,
            scan.len()
        );
    }
    text.replace(
        "<chromatogramList count=\"1\">",
        "<chromatogramList count=\"3\">",
    )
    .replace(
        "</chromatogram></chromatogramList>",
        &format!("</chromatogram>\n{more}</chromatogramList>"),
    )
    .into_bytes()
}

/// The numpress reader gives every chromatogram the kind `mzml::read` gives it in the plain twin: a SIM ion is a SIC, not an SRM transition.
#[test]
fn a_sim_ion_has_the_kind_of_the_engine() {
    let scan = scans();
    let twin = mzml::read(&with_sim_ions(&scan, Cod::Piano)[..]).unwrap();
    let expected: Vec<_> = twin
        .chromatograms
        .iter()
        .map(|c| (c.id.clone(), c.kind))
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(expected[1].1, mzml::ChromKind::Sic);
    let mut l = open(with_sim_ions(
        &scan,
        Cod::Np {
            intensities: Np::Linear,
            zlib: false,
        },
    ));
    let listed: Vec<_> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|v| (v.id, v.tipo))
        .collect();
    assert_eq!(listed, expected);
    for (id, kind) in &expected {
        assert_eq!(l.chromatogram(0, id).unwrap().kind, *kind, "{id}");
    }
}

/// The converted mzML keeps the polarity, the collision energy, the dwell and the window offsets of an SRM chromatogram whose id spells none of them;
/// the traces without such terms are written as before (CONV-SRM-CE-KEPT).
#[test]
fn the_terms_of_an_srm_chromatogram_are_kept() {
    const TERMS: &str = concat!(
        r#"<cvParam cvRef="MS" accession="MS:1000129" name="negative scan" value=""/><userParam name="MS_dwell_time" value="0.02"/>"#,
        r#"<precursor><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="300"/>"#,
        r#"<cvParam cvRef="MS" accession="MS:1000828" name="isolation window lower offset" value="0.35"/></isolationWindow>"#,
        r#"<activation><cvParam cvRef="MS" accession="MS:1000045" name="collision energy" value="25"/></activation></precursor>"#,
        r#"<product><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="200"/>"#,
        r#"<cvParam cvRef="MS" accession="MS:1000829" name="isolation window upper offset" value="0.5"/></isolationWindow></product>"#
    );
    let scan = scans();
    let np = Cod::Np {
        intensities: Np::Linear,
        zlib: false,
    };
    let plain = String::from_utf8(with_sim_ions(&scan, np)).unwrap();
    let srm = plain
        .replace("SIM SIC Q1=300 sample=1 period=1 experiment=1 transition=0", "SRM SIC one")
        .replace(
            "<cvParam cvRef=\"MS\" accession=\"MS:1001472\" name=\"selected ion monitoring chromatogram\"/>",
            &format!("<cvParam cvRef=\"MS\" accession=\"MS:1001473\" name=\"selected reaction monitoring chromatogram\" value=\"\"/>{TERMS}"),
        );
    let mut l = open(srm.into_bytes());
    let entries = l.chromatograms(0).unwrap();
    let empty: Vec<_> = entries.iter().map(|e| e.terms.is_empty()).collect();
    assert_eq!(empty, [true, false, true]);
    let out = written_mzml(&mut l);
    let n = out.len() as u64;
    let mut m = mzlab_core::mzmlhead::Mzml::new(out, n);
    let list = m.chromatograms(0).unwrap();
    for (entry, c) in entries.iter().zip(&list) {
        let terms = m.chromatogram_says(c).unwrap().1;
        assert_eq!((&entry.id, entry.terms), (&c.id, terms));
    }
    let t = entries[1].terms;
    assert_eq!((t.polarity, t.ce, t.dwell), (-1, Some(25.0), Some(0.02)));
    assert_eq!((t.q1, t.q3), ([Some(0.35), None], [None, Some(0.5)]));
}
