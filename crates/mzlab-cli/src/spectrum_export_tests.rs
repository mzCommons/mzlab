//! `spectrum export` of a scan of a file: the charge the file states for the precursor reaches every format, and a scan without one stays at 1.

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Precursore, SpectrumExtra};

use crate::extract::tests::{dir, run};

/// An MS1 and two MS2 scans (the first of a 2+ precursor), with a collision energy of 35, of the maker's file `source`.
fn made(name: &str, source: &str) -> (std::path::PathBuf, String) {
    let d = dir(name);
    let h = Header {
        sources: vec![source.into()],
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &h).unwrap();
    w.open_spectra(3).unwrap();
    for (k, charge) in [None, Some(2), None].into_iter().enumerate() {
        let s = Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: if k == 0 { 1 } else { 2 },
            rt: 1.0 + k as f64 * 0.01,
            polarity: 1,
            mz: vec![150.05, 250.1, 400.2],
            intensity: vec![5e3, 2e4, 9e3],
            ..Default::default()
        };
        let precursors = if k == 0 {
            Vec::new()
        } else {
            vec![Precursore {
                selected_mz: Some(400.2),
                charge,
                energy: Some(("MS:1000045".into(), 35.0)),
                ..Default::default()
            }]
        };
        w.spectrum_with(
            &s,
            &SpectrumExtra {
                precursors,
                ..Default::default()
            },
        )
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("z.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    let f = f.to_string_lossy().into_owned();
    (d, f)
}

/// What a MassBank record asks for besides the spectrum (invented).
const COMPOUND: [&str; 10] = [
    "name=Example",
    "formula=C10H12",
    "smiles=C",
    "inchikey=AAAAAAAAAAAAAA-BBBBBBBBBB-N",
    "authors=A",
    "license=CC BY",
    "contributor=X",
    "id=X1",
    "instrument=I",
    "itype=LC-ESI-IT",
];

/// The unit of the energy is that of the file: a Thermo file states a normalized energy (%), as the page's record says.
#[test]
fn a_normalized_energy_is_not_written_as_ev() {
    for (source, unit) in [("z.raw", "35 % (nominal)"), ("z.wiff", "35 eV")] {
        let (d, f) = made(&format!("spec_export_{}", source.len()), source);
        let mut args = vec!["spectrum", "export", &f, "--format", "massbank"];
        args.extend(["--scan", "3", "--adduct", "[M+H]+"]);
        for field in COMPOUND {
            args.extend(["--set", field]);
        }
        let o = run(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let text = String::from_utf8(o.stdout).unwrap();
        assert!(text.contains(&format!("COLLISION_ENERGY {unit}")), "{text}");
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn the_charge_of_the_precursor_is_exported() {
    let (d, f) = made("spec_export_charge", "z.wiff");
    let get = |format: &str, no: &str| {
        let o = run(&["spectrum", "export", &f, "--format", format, "--scan", no]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    assert!(get("mgf", "2").contains("CHARGE=2+\n"));
    assert!(get("mgf", "3").contains("CHARGE=1+\n"));
    assert!(get("msp", "2").contains("PRECURSORTYPE: [M+2H]2+\n"));
    assert!(get("msp", "3").contains("PRECURSORTYPE: [M+H]+\n"));
    assert!(get("sirius", "2").contains(">ionization [M+2H]2+\n"));
    let _ = std::fs::remove_dir_all(d);
}

/// `--rt A,B`: the mean of the scans, named by their range, with the precursor and energy they share; a window of several precursors asks for one.
#[test]
fn a_window_is_exported_as_one_spectrum() {
    let d = dir("spec_export_window");
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(6).unwrap();
    for k in 0..6usize {
        let prec = if k < 4 { 400.2 } else { 512.3 };
        let s = Spectrum {
            index: k,
            id: format!("scan={}", k + 11),
            level: 2,
            rt: 1.0 + k as f64 * 0.01,
            polarity: 1,
            mz: vec![150.05, 250.1],
            // the first ion is in one scan of four: 1 count over 4 scans
            intensity: vec![if k == 0 { 1.0 } else { 0.0 }, 2000.0 + 100.0 * k as f32],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            precursors: vec![Precursore {
                selected_mz: Some(prec),
                energy: Some(("MS:1000045".into(), 35.0)),
                ..Default::default()
            }],
            ..Default::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("z.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    let f = f.to_string_lossy().into_owned();
    let get = |more: &[&str]| {
        let mut a = vec!["spectrum", "export", &f, "--format", "mgf"];
        a.extend(more);
        run(&a)
    };
    let o = get(&["--rt", "0.9,1.035"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.contains("TITLE=scan=11-14 rt=1.0150 "), "{text}");
    assert!(text.contains("PEPMASS=400.2\n"), "{text}");
    assert!(text.contains(" 2150"), "{text}");
    let o = get(&["--rt", "0.9,2"]);
    assert_eq!(o.code, 5, "{}", o.stderr);
    assert!(o.stderr.contains("err.scan.precursors") && o.stderr.contains("512.3"));
    let o = get(&["--rt", "0.9,2", "--precursor", "512.3"]);
    assert!(String::from_utf8(o.stdout).unwrap().contains("scan=15-16"));
    assert_eq!(get(&["--rt", "5,6"]).code, 5);
    assert_eq!(get(&["--rt", "1", "--precursor", "512.3"]).code, 2);
    let o = run(&["spectrum", "get", &f, "--rt", "0.9,2", "--ms-level", "2"]);
    assert_eq!(o.code, 0);
    assert!(o.stderr.contains("warn.scan.precursors"), "{}", o.stderr);
    let a = [
        "spectrum",
        "get",
        &f,
        "--rt",
        "0.9,2",
        "--ms-level",
        "2",
        "--precursor",
        "400.2",
    ];
    let o = run(&a);
    assert!(o.stderr.is_empty(), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(d);
}

/// A GC-MS file: its scan filters name electron ionisation, or its header does. No `[M+H]+` is assumed, for one scan and for a window.
#[test]
fn an_ei_scan_is_exported_as_ei() {
    for (k, named) in [true, false].into_iter().enumerate() {
        let d = dir(&format!("spec_export_ei_{k}"));
        let part = |kind: &str, acc: &str, name: &str| (kind.into(), acc.into(), name.into());
        let h = Header {
            components: if named {
                Vec::new()
            } else {
                vec![
                    part("source", "MS:1000389", "electron ionization"),
                    part("analyzer", "MS:1000081", "quadrupole"),
                    part("detector", "MS:1000253", "electron multiplier"),
                ]
            },
            ..Default::default()
        };
        let mut w = MzmlWriter::new(Vec::new(), &h).unwrap();
        w.open_spectra(2).unwrap();
        for i in 0..2usize {
            let s = Spectrum {
                index: i,
                id: format!("scan={}", i + 1),
                level: 1,
                rt: 5.0 + i as f64 * 0.01,
                polarity: 1,
                filter: if named {
                    "EI Scan".into()
                } else {
                    String::new()
                },
                mz: vec![77.0, 91.0, 120.0],
                intensity: vec![250.0, 999.0, 300.0],
                ..Default::default()
            };
            w.spectrum_with(&s, &SpectrumExtra::default()).unwrap();
        }
        w.close_spectra().unwrap();
        let f = d.join("gc.mzML");
        std::fs::write(&f, w.finish().unwrap()).unwrap();
        let f = f.to_string_lossy().into_owned();
        for at in ["5", "4.9,5.1"] {
            let o = run(&[
                "spectrum",
                "export",
                &f,
                "--format",
                "msp",
                "--ms-level",
                "1",
                "--rt",
                at,
            ]);
            assert_eq!((o.code, o.stderr.as_str()), (0, ""));
            let text = String::from_utf8(o.stdout).unwrap();
            assert!(
                text.contains("\nIONIZATION: EI\n") && !text.contains("PRECURSOR"),
                "{text}"
            );
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

/// What `spectrum get` writes (a scan without its background, a window) is exported with the file, the scans, the time, the polarity and, for GC-MS, EI.
#[test]
fn the_document_of_spectrum_get_is_exported() {
    for (name, polarity, filter, mode) in [
        ("spec_export_get_ei", 1, "EI Scan", "Positive"),
        ("spec_export_get_neg", -1, "", "Negative"),
    ] {
        let d = dir(name);
        let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
        w.open_spectra(3).unwrap();
        for i in 0..3usize {
            let s = Spectrum {
                index: i,
                id: format!("scan={}", i + 1),
                level: 1,
                rt: 5.0 + i as f64 * 0.01,
                polarity,
                filter: filter.into(),
                mz: vec![77.0, 91.0, 207.0],
                intensity: vec![250.0, 999.0 + 900.0 * i as f32, 300.0],
                ..Default::default()
            };
            w.spectrum_with(&s, &SpectrumExtra::default()).unwrap();
        }
        w.close_spectra().unwrap();
        let f = d.join("gc.mzML");
        std::fs::write(&f, w.finish().unwrap()).unwrap();
        let f = f.to_string_lossy().into_owned();
        let j = d.join("s.json").to_string_lossy().into_owned();
        for (args, scans) in [
            (&["--rt", "5.02", "--minus-rt", "5,5"][..], "3"),
            (&["--rt", "4.9,5.1"][..], "1-3"),
        ] {
            let mut a = vec!["spectrum", "get", &f, "--out", &j];
            a.extend(args);
            assert_eq!(run(&a).code, 0);
            let o = run(&["spectrum", "export", "--spectrum", &j, "--format", "msp"]);
            assert_eq!(o.code, 0, "{}", o.stderr);
            let text = String::from_utf8(o.stdout).unwrap();
            assert!(text.contains(&format!("_scan_{scans}\n")), "{text}");
            assert!(text.contains(&format!("IONMODE: {mode}\n")), "{text}");
            assert_eq!(
                text.contains("\nIONIZATION: EI\n"),
                filter == "EI Scan",
                "{text}"
            );
            assert!(
                !text.contains("PRECURSOR"),
                "no precursor was measured: {text}"
            );
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
