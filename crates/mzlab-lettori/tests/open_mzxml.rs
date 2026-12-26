//! The module `aperti` reads an mzXML (docs/agenti/readers-open.md): files built here in every form (32 and 64 bit, zlib or not, with and without `<index>`, flat and nested), SRM scans,
//! the `method/1` document and the header of the mzML we write. The real-data parity is in `open_mzxml_hostile.rs` (it needs `MZLAB_DATI`).
#![cfg(feature = "aperti")]

mod common;

use common::mzxml::*;
use common::{file_set, written_mzml};
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::Fiducia;

fn options() -> Vec<Opz> {
    let mut v = Vec::new();
    for a64 in [false, true] {
        for zlib in [false, true] {
            for index in [false, true] {
                for nested in [false, true] {
                    v.push(Opz {
                        a64,
                        zlib,
                        index,
                        nested,
                        attributes: true,
                    });
                }
            }
        }
    }
    v
}

#[test]
fn every_shape_opens_and_returns_as_written() {
    let scan = run();
    for o in options() {
        let source = if o.nested { nest(&scan) } else { scan.clone() };
        let mut l = open_mzxml(mzxml(&source, o));
        assert_eq!(l.samples()[0].scansioni, scan.len());
        for (k, x) in scan.iter().enumerate() {
            let s = l.scan(0, k).unwrap();
            assert_eq!(s.mz.len(), x.mz.len());
            for i in 0..s.mz.len() {
                if o.a64 {
                    assert_eq!(s.mz[i], x.mz[i]);
                    assert_eq!(s.intensity_f64(i), x.it[i]);
                } else {
                    assert_eq!(s.mz[i], f64::from(x.mz[i] as f32));
                    assert_eq!(s.intensity_f64(i), f64::from(x.it[i] as f32));
                }
            }
            assert_eq!(s.level, x.level);
            assert_eq!(s.polarity, 1);
            assert_eq!(s.precursor, x.prec);
            assert!((s.rt - x.rt_s / 60.0).abs() < 1e-12);
            assert_eq!(s.id, format!("scan={}", x.num));
            assert!(!s.profile);
        }
    }
}

#[test]
fn the_index_gives_level_precursor_and_tic_without_reading_peaks() {
    let scan = run();
    let mut l = open_mzxml(mzxml(&scan, FLAT));
    let ind = l.index(0).unwrap();
    assert_eq!(ind.len(), 5);
    assert_eq!(ind[1].livello, 2);
    assert_eq!(ind[1].precursore, Some(412.25));
    assert!((ind[3].tic - scan[3].it.iter().sum::<f64>()).abs() < 1e-9);
    assert!(ind[1].position.is_some());
}

#[test]
fn tic_and_bpc_are_computed_from_peaks_when_the_file_omits_them() {
    let scan = run();
    let mut l = open_mzxml(mzxml(
        &scan,
        Opz {
            attributes: false,
            ..FLAT
        },
    ));
    let entries = l.chromatograms(0).unwrap();
    assert!(entries
        .iter()
        .any(|v| v.id == "TIC" && v.tipo == ChromKind::Tic));
    let tic = l.chromatogram(0, "TIC").unwrap();
    let one: Vec<&Sc> = scan.iter().filter(|x| x.level == 1).collect();
    assert_eq!(tic.time.len(), one.len());
    for (i, x) in one.iter().enumerate() {
        assert!((tic.intensity[i] - x.it.iter().sum::<f64>()).abs() < 1e-9);
        assert!((tic.time[i] - x.rt_s / 60.0).abs() < 1e-12);
    }
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert!((bpc.intensity[0] - one[0].it.iter().copied().fold(0.0, f64::max)).abs() < 1e-9);
    assert!(l.chromatogram(0, "XIC").is_err());
}

#[test]
fn srm_scans_become_chromatograms() {
    let mut scan = Vec::new();
    for (k, rt) in [6.0, 7.0, 8.0].iter().enumerate() {
        for (j, (q1, q3)) in [(300.2, 150.1), (300.2, 200.3), (410.4, 120.0)]
            .iter()
            .enumerate()
        {
            let mut x = sc((k * 3 + j + 1) as u32, 2, *rt, 1, Some(*q1));
            x.mz = vec![*q3];
            x.it = vec![100.0 * (j + 1) as f64 + k as f64];
            x.kind = "SRM";
            scan.push(x);
        }
    }
    let mut l = open_mzxml(mzxml(&scan, FLAT));
    let srm: Vec<_> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .filter(|v| v.tipo == ChromKind::Srm)
        .collect();
    assert_eq!(srm.len(), 3);
    let c = l.chromatogram(0, &srm[0].id).unwrap();
    assert_eq!(c.time.len(), 3);
    assert_eq!(c.q1, Some(300.2));
    assert_eq!(c.q3, Some(150.1));
}

#[test]
fn recognises_by_bytes_not_by_name() {
    let mut good = file_set("x.mzXML", mzxml(&run(), FLAT));
    assert!(mzlab_lettori::riconosci(&mut good).is_some_and(|v| v.id == "mzxml"));
    let mut other = file_set("x.mzXML", b"<?xml version=\"1.0\"?><altro/>".to_vec());
    assert!(mzlab_lettori::riconosci(&mut other).is_none());
    let v = (mzlab_lettori::open::mzxml::ENTRY.riconosci)(&mut good);
    assert_eq!(v, Fiducia::Si);
}

#[test]
fn the_method_and_the_header_carry_instrument_file_and_software() {
    let mut l = open_mzxml(mzxml(&run(), FLAT));
    let m = l.method(0).unwrap();
    for t in [
        "\"format\":\"mzxml\"",
        "Thermo Scientific",
        "Q Exactive",
        "Xcalibur",
        "msconvert",
        "\"type\":\"ESI\"",
        "Orbitrap",
        "\"user\":\"Mario Verdi\"",
    ] {
        assert!(m.contains(t), "{t} missing in {m}");
    }
    let h = l.mzml_header(0).unwrap().unwrap();
    assert_eq!(
        h.instrument.as_ref().map(|i| i.1.as_str()),
        Some("Q Exactive")
    );
    assert_eq!(h.sources, vec!["campione.raw".to_string()]);
    assert_eq!(
        h.source_sha1,
        vec!["0123456789abcdef0123456789abcdef01234567".to_string()]
    );
    assert!(h.run_params.iter().any(|(k, _)| k == "mzLab method/1"));
    let mzml = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(mzml.contains("<spectrumList count=\"5\""));
    assert!(mzml.contains("Q Exactive"));
}

#[test]
fn the_header_carries_every_scan_attribute() {
    let mut l = open_mzxml(mzxml(&run(), FLAT));
    let fields = l.scan_header(0, 1).unwrap();
    let value = |n: &str| {
        fields
            .iter()
            .find(|c| c.name == n)
            .map(|c| c.valore.clone())
    };
    assert_eq!(value("msLevel").as_deref(), Some("2"));
    assert_eq!(value("scanType").as_deref(), Some("Full"));
    assert_eq!(value("precursorMz.precursorCharge").as_deref(), Some("2"));
    assert_eq!(value("peaks.precision").as_deref(), Some("64"));
    assert_eq!(value("ion injection time").as_deref(), Some("12.5"));
}

/// The mzML of an mzXML carries the charge and the activation of each precursor (`extra_mzml` of the scan just read).
#[test]
fn the_written_mzml_keeps_the_precursor_charge_and_activation() {
    let mut l = open_mzxml(mzxml(&run(), FLAT));
    let x = String::from_utf8(written_mzml(&mut l)).unwrap();
    let precursors: Vec<&str> = x.split("<precursor>").skip(1).collect();
    assert!(!precursors.is_empty());
    for p in precursors {
        let p = &p[..p.find("</precursor>").unwrap()];
        assert!(
            p.contains(r#"accession="MS:1000041" name="charge state" value="2""#),
            "{p}"
        );
        assert!(p.contains(r#"accession="MS:1000133""#), "{p}");
    }
}

/// The path of the parent file is identity (it names a folder of the acquisition PC); its type is not.
#[test]
fn the_parent_file_path_is_marked_as_identity() {
    let mut l = open_mzxml(mzxml(&run(), FLAT));
    let m = l.method(0).unwrap();
    let field = |key: &str| {
        let i = m.find(&format!("\"key\":\"{key}\"")).unwrap();
        let end = i + m[i..].find('}').unwrap();
        m[i..end].to_string()
    };
    assert!(field("fileName").contains("\"identity\":true"), "{m}");
    assert!(!field("fileType").contains("identity"), "{m}");
}

/// msconvert writes the first analyzer alone: the peaks say the rest, for the reader as for the mzML it is written to.
#[test]
fn a_lone_quadrupole_with_close_peaks_is_high_resolution() {
    for (step, high) in [(0.012, true), (0.4, false)] {
        let scans: Vec<Sc> = (1..=6)
            .map(|n| {
                let mut s = sc(n, 1, 6.0 * f64::from(n), 60, None);
                s.mz = (0..60)
                    .map(|i| 100.0 + f64::from(i / 2) * 2.5 + f64::from(i % 2) * step)
                    .collect();
                s
            })
            .collect();
        let text = String::from_utf8(mzxml(&scans, FLAT)).unwrap();
        let mut l = open_mzxml(
            text.replace("Orbitrap", "quadrupole")
                .replace("inductive detector", "electron multiplier")
                .into_bytes(),
        );
        let from_reader = mzlab_core::mzidx_reader::righe(&mut *l, 0).unwrap();
        let mut written = written_mzml(&mut l);
        let n = written.len() as u64;
        let from_mzml = mzlab_core::scantable::read(&mut written, n).unwrap();
        for t in [from_reader, from_mzml] {
            let an = if high { "HRMS" } else { "SQMS" };
            assert_eq!(t.hr1, high);
            assert!(t.rows.iter().all(|r| r.an == an), "{step}");
        }
    }
}

/// A hybrid lists an `msInstrument` for each analyzer, and a scan names its own: the last of the list is not the instrument of the run.
#[test]
fn a_scan_takes_the_instrument_it_names() {
    let text = String::from_utf8(mzxml(&run(), FLAT)).unwrap();
    let second = "</msInstrument>\n<msInstrument msInstrumentID=\"2\"><msManufacturer category=\"msManufacturer\" value=\"Thermo Scientific\"/>\
        <msModel category=\"msModel\" value=\"Another model\"/><msIonisation category=\"msIonisation\" value=\"ESI\"/>\
        <msMassAnalyzer category=\"msMassAnalyzer\" value=\"radial ejection linear ion trap\"/>\
        <msDetector category=\"msDetector\" value=\"electron multiplier\"/></msInstrument>\n";
    let text = text.replacen("</msInstrument>\n", second, 1);
    // the MS1 scans name the first, the MS2 scans the second
    let text = text
        .replace("msLevel=\"1\"", "msLevel=\"1\" msInstrumentID=\"1\"")
        .replace("msLevel=\"2\"", "msLevel=\"2\" msInstrumentID=\"2\"");
    let mut l = open_mzxml(text.into_bytes());
    let header = l.mzml_header(0).unwrap().unwrap();
    assert_eq!(header.instrument.unwrap().1, "Q Exactive");
    let from_reader = mzlab_core::mzidx_reader::righe(&mut *l, 0).unwrap();
    let mut written = written_mzml(&mut l);
    let n = written.len() as u64;
    let from_mzml = mzlab_core::scantable::read(&mut written, n).unwrap();
    for t in [from_reader, from_mzml] {
        assert!(t.hr1);
        for r in &t.rows {
            assert_eq!(r.an, if r.level == 1 { "FTMS" } else { "ITMS" });
        }
    }
}

/// An mzXML of a Q-Orbitrap names the quadrupole and the detector: the detector is enough.
#[test]
fn an_image_current_detector_is_high_resolution_whatever_the_peaks() {
    let text = String::from_utf8(mzxml(&run(), FLAT)).unwrap();
    let mut l = open_mzxml(text.replace("Orbitrap", "quadrupole").into_bytes());
    let from_reader = mzlab_core::mzidx_reader::righe(&mut *l, 0).unwrap();
    let mut written = written_mzml(&mut l);
    let n = written.len() as u64;
    let from_mzml = mzlab_core::scantable::read(&mut written, n).unwrap();
    for t in [from_reader, from_mzml] {
        assert!(t.hr1 && t.rows.iter().all(|r| r.an == "FTMS"));
    }
}

#[test]
fn a_parent_that_comes_out_of_order_is_named() {
    let mut scans = vec![
        sc(10, 1, 6.0, 30, None),
        sc(2, 2, 6.4, 12, Some(412.25)),
        sc(7, 2, 6.8, 9, Some(520.5)),
    ];
    let text = |s: &[Sc]| {
        let t = String::from_utf8(mzxml(s, FLAT)).unwrap();
        // the first MS2 names scan 10, the second a scan the file has not
        let t = t.replacen("<precursorMz", "<precursorMz precursorScanNum=\"10\"", 1);
        let (a, b) = t.split_at(t.rfind("<precursorMz").unwrap());
        a.to_string() + &b.replacen("<precursorMz", "<precursorMz precursorScanNum=\"4\"", 1)
    };
    for _ in 0..2 {
        let mut l = open_mzxml(text(&scans).into_bytes());
        let written = String::from_utf8(written_mzml(&mut l)).unwrap();
        assert_eq!(written.matches("spectrumRef=\"scan=10\"").count(), 1);
        assert!(!written.contains("spectrumRef=\"scan=4\""));
        // the same with the numbers in order
        scans[1].num = 12;
        scans[2].num = 13;
    }
}

#[test]
fn tags_inside_a_cdata_section_are_text() {
    let whole = String::from_utf8(mzxml(&run(), FLAT)).unwrap();
    let text = "<![CDATA[ </msRun> <scan num=\"9\"> </scan> </peaks> ]]>";
    // in the header, with the section across the blocks of the pass too, and inside a scan before its peaks
    let across = format!(
        "<comment><![CDATA[{}</msRun>]]></comment>",
        "x".repeat(1 << 20)
    );
    let cases = [
        whole.replacen(
            "</dataProcessing>",
            &format!("<comment>{text}</comment></dataProcessing>"),
            1,
        ),
        whole.replacen(
            "</dataProcessing>",
            &format!("{across}</dataProcessing>"),
            1,
        ),
        whole.replacen(
            "<peaks",
            &format!("<nameValue name=\"n\" value=\"v\">{text}</nameValue><peaks"),
            1,
        ),
    ];
    for t in cases {
        let mut l = open_mzxml(t.into_bytes());
        assert_eq!(l.samples()[0].scansioni, 5);
        for (k, x) in run().iter().enumerate() {
            assert_eq!(l.scan(0, k).unwrap().mz, x.mz);
        }
    }
}

/// `retentionTime` is optional: a file without one says so, for the whole run and for each spectrum written; one time in the file is enough not to.
#[test]
fn a_file_that_states_no_time_says_so() {
    let text = String::from_utf8(mzxml(
        &[sc(1, 1, 6.0, 30, None), sc(2, 2, 7.0, 12, Some(412.25))],
        FLAT,
    ))
    .unwrap();
    let first = text.replace(" retentionTime=\"PT7S\"", "");
    let none = first.replace(" retentionTime=\"PT6S\"", "");
    assert!(first.len() < text.len() && none.len() < first.len());
    for (text, untimed) in [(text, false), (first, false), (none, true)] {
        let mut l = open_mzxml(text.into_bytes());
        assert_eq!(l.losses(0).unwrap().no_times, untimed);
        let out = String::from_utf8(written_mzml(&mut l)).unwrap();
        assert_eq!(!out.contains("MS:1000016"), untimed);
    }
}
