//! The reader of an FT-ICR run with its signal alone (docs/agenti/bruker-ftms.md): the masses and the heights computed from an invented signal, what the settings
//! and the list say, a signal cut short, settings that are missing or cannot be used.
#![cfg(feature = "brukerftms")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_ftms;

use common_ftms::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;
use std::f64::consts::PI;

fn open(files: Vec<(String, Vec<u8>)>) -> Result<Box<dyn Reader>, String> {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito()).map_err(|e| e.to_string())
}

/// `fid` with these settings.
fn one(settings: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    vec![
        ("x.d/fid".into(), ser(1)),
        ("x.d/Test.m/apexAcquisition.method".into(), settings),
    ]
}

/// The height the definition of the transform gives at the frequency of `mz`, with the sine bell.
fn height(signal: &[i32], mz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (j, v) in signal.iter().enumerate() {
        let weighed = f64::from(*v) * (PI * j as f64 / POINTS as f64).sin();
        let turn = 2.0 * PI * hertz(mz) * j as f64 / (2.0 * HIGHEST);
        re += weighed * turn.cos();
        im -= weighed * turn.sin();
    }
    re.hypot(im)
}

#[test]
fn the_spectra_are_those_of_the_signal() {
    let mut l = open(folder("x.d", 3)).unwrap();
    assert_eq!(l.format().id(), "bruker-ftms");
    let index = l.index(0).unwrap().to_vec();
    assert_eq!(index.len(), 3);
    for (k, e) in index.iter().enumerate() {
        assert_eq!((e.livello, e.polarita), (1, -1));
        let s = l.scan(0, k).unwrap();
        assert!(s.profile && s.mz.is_sorted());
        assert!(s.mz[0] >= 330.0 * (1.0 - 1e-8) && *s.mz.last().unwrap() <= 1000.0);
        for (ion, _) in IONS {
            let near = |m: &f64| (m - ion).abs() < 5.0;
            let points = (0..s.mz.len()).filter(|&i| near(&s.mz[i]));
            let top = points.max_by(|&a, &b| s.intensity[a].total_cmp(&s.intensity[b]));
            let top = top.unwrap();
            let step = s.mz[top + 1] - s.mz[top - 1];
            assert!((s.mz[top] - ion).abs() < step, "{} {ion}", s.mz[top]);
            let own = height(&signal(k), s.mz[top]);
            assert!((f64::from(s.intensity[top]) / own - 1.0).abs() < 1e-5);
        }
    }
    let text = mzml(&mut *l);
    for has in [
        "fourier transform ion cyclotron resonance",
        "solariX",
        "2020-02-03T04:05:06",
        "electrospray ionization",
        "<run id=\"x\"",
        "name=\"x.d/ser\"",
    ] {
        assert!(text.contains(has), "{has}");
    }
    assert_eq!(l.losses(0).unwrap().cause, "");
}

#[test]
fn a_run_of_many_signals_keeps_the_peaks() {
    let mut l = open(folder("x.d", 20)).unwrap();
    let whole = open(folder("x.d", 1)).unwrap().scan(0, 0).unwrap();
    let kept = l.scan(0, 0).unwrap();
    assert!(!kept.mz.is_empty() && kept.mz.len() < whole.mz.len());
    let top = |y: &[f32]| y.iter().copied().fold(0.0, f32::max);
    assert_eq!(top(&kept.intensity), top(&whole.intensity));
    assert_eq!(l.index(0).unwrap().len(), 20);
}

/// The form with a term in 1/m² has the shift with the other sign.
#[test]
fn a_third_constant_moves_the_masses() {
    let third = 9000.0;
    let mut l = open(one(method_with("Broadband", "3", "9000", ""))).unwrap();
    let plain = open(one(method())).unwrap().scan(0, 0).unwrap();
    let s = l.scan(0, 0).unwrap();
    let hertz = |m: f64| MASSES[0] / m + third / (m * m) + MASSES[1];
    let shift = plain.mz.len() as i64 - s.mz.len() as i64;
    assert!(shift.abs() <= 2);
    for w in s.mz.windows(2) {
        let step = 2.0 * HIGHEST / (4 * POINTS) as f64;
        assert!((hertz(w[0]) - hertz(w[1]) - step).abs() < 1e-6);
        assert!((hertz(w[0]) / step - (hertz(w[0]) / step).round()).abs() < 1e-6);
    }
}

#[test]
fn an_isolation_is_the_precursor() {
    let mut l = open(one(method_with("Broadband", "0", "0", ISOLATION))).unwrap();
    let e = l.index(0).unwrap()[0].clone();
    assert_eq!((e.livello, e.precursore), (2, Some(812.25)));
    let text = mzml(&mut *l);
    // without the line of a sequence the run started when its settings were saved
    for has in [
        "2020-01-02T03:04:05",
        "collision energy",
        "isolation window lower offset",
    ] {
        assert!(text.contains(has), "{has}");
    }
}

#[test]
fn a_run_from_a_plate_is_maldi() {
    let plate =
        "<section title=\"LC\"><param title=\"LC Mode\" value=\"MALDI_Automation\"/></section>";
    let mut l = open(one(method_with("Broadband", "0", "0", plate))).unwrap();
    let text = mzml(&mut *l);
    assert!(text.contains("matrix-assisted laser desorption ionization"));
    assert!(!text.contains("electrospray"));
}

#[test]
fn a_signal_cut_short_is_told() {
    let mut files = folder("x.d", 3);
    let half = files[0].1.len() * 5 / 6;
    files[0].1.truncate(half);
    let mut l = open(files).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 3);
    assert!(!l.scan(0, 2).unwrap().mz.is_empty());
    assert_eq!(l.losses(0).unwrap().cause, TRUNCATED);
}

/// The method or the list of the scans without its end: the spectra are read as before and the read says that something is missing.
#[test]
fn a_method_or_a_list_that_stops_is_told() {
    let whole = folder("x.d", 2);
    let same = open(whole.clone()).unwrap().scan(0, 0).unwrap();
    // the list after its first line, and the method after the values the masses need
    for (file, after) in [(1, "</scan>"), (3, "</paramlist>")] {
        let b = &whole[file].1;
        let at = String::from_utf8_lossy(b).find(after).unwrap() + after.len();
        for zeros in [0, b.len() - at] {
            let mut files = whole.clone();
            files[file].1.truncate(at);
            files[file].1.resize(at + zeros, 0);
            let mut l = open(files).unwrap();
            let losses = l.losses(0).unwrap();
            assert_eq!((losses.lost(), losses.cause), (0, "warn.file.settingsCut"));
            assert!(losses.partial());
            let s = l.scan(0, 0).unwrap();
            assert_eq!(
                (s.mz, s.intensity),
                (same.mz.clone(), same.intensity.clone())
            );
        }
    }
}

/// A copy with the right length and zeros at its end gives what the same copy cut there gives.
#[test]
fn signals_that_end_with_zeros_are_as_cut() {
    let whole = folder("x.d", 3);
    let len = whole[0].1.len();
    for (at, scans, lost) in [(len * 5 / 6, 3, 1), (len / 3, 1, 2), (len * 7 / 20, 1, 2)] {
        for zeros in [0, len - at] {
            let mut files = whole.clone();
            files[0].1.truncate(at / 4 * 4);
            files[0].1.resize(at / 4 * 4 + zeros, 0);
            let mut l = open(files).unwrap();
            let losses = l.losses(0).unwrap();
            assert_eq!(
                (l.index(0).unwrap().len(), losses.lost()),
                (scans, lost),
                "{at} {zeros}"
            );
            assert_eq!(losses.cause, TRUNCATED);
        }
    }
}

#[test]
fn settings_that_do_not_serve_are_refused() {
    let e = open(one(method_with("Narrowband", "3", "0", "")))
        .err()
        .unwrap();
    assert!(e.contains("Narrowband"), "{e}");
    let e = open(one(b"<method/>".to_vec())).err().unwrap();
    assert!(e.contains("no TD"), "{e}");
    let mut files = folder("x.d", 1);
    files.truncate(3);
    let e = open(files).err().unwrap();
    assert!(e.contains("err.file.brukerFtms"), "{e}");
}
