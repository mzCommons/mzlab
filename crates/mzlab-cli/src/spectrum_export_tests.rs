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
