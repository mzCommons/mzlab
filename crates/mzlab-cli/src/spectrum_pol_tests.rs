//! Positive and negative scans in turn: a window is refused without `--polarity`, and with it holds the peaks of that polarity alone.

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use crate::extract::tests::{dir, doc_points, run};

/// Eight MS1 scans every 3 s, positive (a peak at 100) and negative (a peak at 300) in turn.
fn switching(tag: &str) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(8).unwrap();
    for i in 0..8 {
        let pos = i % 2 == 0;
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.05 * i as f64,
            polarity: if pos { 1 } else { -1 },
            mz: vec![if pos { 100.0 } else { 300.0 }],
            intensity: vec![1000.0],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("switch.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

fn mzs(a: &[&str]) -> Vec<String> {
    let o = run(a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    doc_points(&text).into_iter().map(|p| p.0).collect()
}

fn refused(a: &[&str], key: &str) {
    let mut a = a.to_vec();
    a.push("--json");
    let o = run(&a);
    assert_eq!(o.code, 2, "{}", o.stderr);
    let e = String::from_utf8(o.stdout).unwrap();
    assert!(e.contains(key), "{e}");
}

#[test]
fn a_window_of_both_polarities_is_never_averaged() {
    let (d, f) = switching("spec_pol");
    let get = ["spectrum", "get", f.as_str(), "--rt", "0,1"];
    refused(&get, "err.spectrum.polarities");
    for (sign, mz) in [("+", "100"), ("-", "300")] {
        let mut a = get.to_vec();
        a.extend(["--polarity", sign]);
        assert_eq!(mzs(&a), [mz], "{sign}");
        a.push("--sum");
        assert_eq!(mzs(&a), [mz], "sum {sign}");
    }
    // one scan is one polarity: no question to ask
    assert_eq!(mzs(&["spectrum", "get", &f, "--rt", "0.05"]), ["300"]);
    assert_eq!(
        mzs(&["spectrum", "get", &f, "--rt", "0.05", "--polarity", "+"]),
        ["100"]
    );
    refused(
        &["spectrum", "get", &f, "--scan", "2", "--polarity", "+"],
        "err.spectrum.polarity.scan",
    );
    // the blank is read in the polarity of the spectrum
    assert!(mzs(&[
        "spectrum",
        "get",
        &f,
        "--rt",
        "0,1",
        "--polarity",
        "-",
        "--minus-rt",
        "0,1",
    ])
    .is_empty());
    let export = ["spectrum", "export", f.as_str(), "--format", "mgf"];
    let window = ["--rt", "0,1", "--ms-level", "1"];
    refused(&[&export[..], &window].concat(), "err.spectrum.polarities");
    let o = run(&[&export[..], &window, &["--polarity", "-"]].concat());
    assert_eq!(o.code, 0, "{}", o.stderr);
    let mgf = String::from_utf8(o.stdout).unwrap();
    assert!(mgf.contains("300") && !mgf.contains("\n100"), "{mgf}");
    let _ = std::fs::remove_dir_all(d);
}
