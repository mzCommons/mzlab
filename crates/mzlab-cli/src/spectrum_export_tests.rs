//! `spectrum export` of a scan of a file: the charge the file states for the precursor reaches every format, and a scan without one stays at 1.

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Precursore, SpectrumExtra};

use crate::extract::tests::{dir, run};

#[test]
fn the_charge_of_the_precursor_is_exported() {
    let d = dir("spec_export_charge");
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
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
