//! The reader of the first JEOL AccuTOF (docs/agenti/fastflight.md) on a run made in the test: points, masses, times, a run without calibration, cut and damaged files. Invented numbers only.
#![cfg(feature = "misc")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_fastflight;

use common_fastflight::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, NO_CALIBRATION, TRUNCATED};
use mzlab_lettori::pair::{is_part_in_dir, others_in_dir};
use reader_text::mzml;

type Files = Vec<(String, Vec<u8>)>;

fn open(files: Files) -> Result<Box<dyn Reader>, String> {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito()).map_err(|e| e.to_string())
}

fn with(at: usize, bytes: Vec<u8>) -> Files {
    let mut files = set("MsData");
    files[at].1 = bytes;
    files
}

fn times(l: &mut dyn Reader) -> Vec<f64> {
    l.index(0).unwrap().iter().map(|e| e.rt).collect()
}

fn minutes(k: u32) -> f64 {
    f64::from(ticks(k)) * 0.0025 / 60.0
}

/// Every channel with its counts above the constant of the digitizer.
fn whole(l: &mut dyn Reader, k: usize) {
    let s = l.scan(0, k).unwrap();
    assert!(s.profile);
    assert_eq!(s.mz.len(), CHANNELS as usize);
    for (c, (m, y)) in (1..).zip(s.mz.iter().zip(&s.intensity)) {
        let counts = PEAKS.iter().find(|p| p.0 == c).map_or(0, |p| p.1);
        assert!((m - mz(c)).abs() < 1e-9, "{c}: {m}");
        assert_eq!(*y, counts as f32, "{c}");
    }
}

#[test]
fn the_files_are_one_run_with_masses_and_times() {
    for turn in 0..3 {
        let mut files = set("day/Run 7/MsData");
        files.rotate_left(turn);
        let mut l = open(files).unwrap();
        assert_eq!(l.format().id(), "jeol-fastflight");
        assert_eq!(l.samples()[0].name, "Run 7");
        let want: Vec<f64> = (0..SPECTRA).map(minutes).collect();
        for (a, b) in times(&mut *l).iter().zip(&want) {
            assert!((a - b).abs() < 1e-12);
        }
        for k in 0..SPECTRA {
            whole(&mut *l, k as usize);
            assert_eq!(l.index(0).unwrap()[k as usize].tic, f64::from(total(k)));
        }
        assert_eq!(l.losses(0).unwrap().cause, "");
        let text = mzml(&mut *l);
        assert!(text.contains(&ZERO.to_string()));
        let stated = format!("name=\"total ion current\" value=\"{}\"", total(1));
        assert!(text.contains(&stated));
    }
}

#[test]
fn a_run_without_calibration_keeps_its_traces_and_counts_its_spectra() {
    let mut files = set("MsData");
    files.pop();
    let mut l = open(files).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!(
        (lost.declared, lost.read, lost.cause),
        (SPECTRA as usize, 0, NO_CALIBRATION)
    );
    assert!(l.index(0).unwrap().is_empty());
    let totals: Vec<f64> = (0..SPECTRA).map(|k| f64::from(total(k))).collect();
    assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity, totals);
    assert_eq!(l.chromatogram(0, "BPC").unwrap().intensity, [900.0; 3]);
    // who writes the calibration finds the channel of the peak here: 4, 5 and 6 with 200, 900 and 300 counts
    assert!(l.method(0).unwrap().contains("5.07"));
}

#[test]
fn a_calibration_is_points_or_a_polynomial() {
    let first = |text: &str| {
        let mut l = open(with(2, text.as_bytes().to_vec()))?;
        Ok::<f64, String>(l.scan(0, 0).unwrap().mz[0])
    };
    assert!((first("polynomial 1e-4 0.1 25\n").unwrap() - mz(1)).abs() < 1e-9);
    assert!((first("\u{feff}2;25.2004 # a\r\n\r\n14;26.4196\r\n").unwrap() - mz(1)).abs() < 1e-9);
    for wrong in [
        "",
        "5 100",
        "5 100\n5 120",
        "5 100\n9 80",
        "5 x\n9 80",
        "1 2 3",
        "5 -1\n9 80",
        "polynomial 3",
        "polynomial 1 nan",
        "polynomial -1 0",
    ] {
        let e = first(wrong)
            .err()
            .unwrap_or_else(|| panic!("{wrong:?} was read"));
        assert!(e.contains("err.file.fastflightCalibration"), "{wrong}: {e}");
    }
}

#[test]
fn an_index_alone_names_what_it_lacks() {
    let e = open(vec![("a/MsData.FFC".into(), ffc())]).err().unwrap();
    assert!(
        e.contains("err.file.fastflightSet") && e.contains("MsData.FFC"),
        "{e}"
    );
    let e = open(vec![("x.ffc".into(), b"not an index".repeat(9))]);
    assert!(e.err().unwrap().contains("err.file.not"));
}

#[test]
fn a_cut_index_finds_the_other_spectra_in_the_data() {
    for n in 40..ffc().len() {
        let mut l = open(with(0, ffc()[..n].to_vec())).unwrap();
        for (k, t) in times(&mut *l).into_iter().enumerate() {
            assert!((t - minutes(k as u32)).abs() < 1e-12, "{n}");
        }
        for k in 0..SPECTRA as usize {
            whole(&mut *l, k);
        }
    }
}

#[test]
fn cut_spectra_keep_what_is_there_and_say_so() {
    let all = fft();
    for n in 0..all.len() {
        match open(with(1, all[..n].to_vec())) {
            Err(e) => assert!(
                n < 100 && e.contains("err.file.exchangeDamaged"),
                "{n}: {e}"
            ),
            Ok(mut l) => {
                let lost = l.losses(0).unwrap();
                assert_eq!(lost.cause, TRUNCATED, "{n}");
                (0..lost.read).for_each(|k| whole(&mut *l, k));
            }
        }
    }
}

#[test]
fn a_damaged_frame_costs_its_spectrum_alone() {
    let (one, mut b) = (spectrum(0).len(), fft());
    let start = b.len() - 2 * one;
    b[start..start + 3].fill(7);
    let mut l = open(with(1, b)).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read), (3, 2));
    whole(&mut *l, 0);
    whole(&mut *l, 2);
    assert!(l.scan(0, 1).unwrap().mz.len() < CHANNELS as usize);
}

#[test]
fn the_folder_gives_the_files_of_a_run() {
    let d = std::env::temp_dir().join(format!("mzlab-fastflight-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let at = |n: &str| d.join(n);
    for n in ["MsData.FFC", "MsData.FFT", "msdata.mzcal", "b.fft"] {
        std::fs::write(at(n), b"x").unwrap();
    }
    let others = [at("MsData.FFT"), at("msdata.mzcal")];
    assert_eq!(others_in_dir(&at("MsData.FFC")), others);
    assert!(is_part_in_dir(&at("MsData.FFT")) && is_part_in_dir(&at("msdata.mzcal")));
    assert!(!is_part_in_dir(&at("b.fft")) && !is_part_in_dir(&at("MsData.FFC")));
    std::fs::remove_dir_all(&d).unwrap();
}
