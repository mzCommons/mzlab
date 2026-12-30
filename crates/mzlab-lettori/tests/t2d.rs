//! The reader of `.t2d` files (docs/agenti/sciex-t2d.md) on spectra made in the test: MS and MS/MS, the calibration in use, cut and damaged files. Invented numbers only.
#![cfg(feature = "t2d")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_t2d;

use common_t2d::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: "plate/A1_MS_1.T2D".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

/// The m/z and the counts the reader must give: every point from time zero on.
fn want(f: &T2d) -> (Vec<f64>, Vec<f32>) {
    let from = (0..f.counts.len()).find(|&i| f.start + i as f64 * f.step >= f.coefficients[0]);
    let from = from.unwrap();
    (
        (from..f.counts.len()).map(|i| f.mz(i)).collect(),
        f.counts[from..].to_vec(),
    )
}

#[test]
fn a_file_is_a_run_of_one_profile_spectrum() {
    for (f, level, filter) in [
        (ms(), 1, "TOF MS reflector"),
        (T2d { kind: 1, ..ms() }, 1, "TOF MS linear"),
        (msms(), 2, "TOF MS2 1444.0000"),
        // a kind never seen: the calibration says the level
        (T2d { kind: 9, ..ms() }, 1, "TOF MS"),
        (T2d { kind: 9, ..msms() }, 2, "TOF MS2 1444.0000"),
    ] {
        let mut l = open(f.bytes()).unwrap();
        assert_eq!(l.format().id(), "sciex-t2d");
        assert_eq!(l.samples()[0].name, "A1_MS_1.T2D");
        let e = l.index(0).unwrap().to_vec();
        assert_eq!(
            (e.len(), e[0].livello, e[0].filtro.as_str()),
            (1, level, filter)
        );
        let s = l.scan(0, 0).unwrap();
        let (mz, y) = want(&f);
        assert_eq!(s.intensity, y);
        assert!(s.profile && s.mz.len() == mz.len());
        let far =
            s.mz.iter()
                .zip(&mz)
                .map(|(a, b)| (a - b).abs() / b.max(1.0));
        assert!(far.fold(0.0, f64::max) < 1e-9, "{filter}");
        let total: f64 = y.iter().map(|&v| f64::from(v)).sum();
        assert_eq!((e[0].tic, e[0].base_peak), (total, Some(505.5)));
        assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity, [total]);
        assert_eq!((l.missing(0), l.losses(0).unwrap().cause), (0, ""));
    }
}

#[test]
fn the_mzml_names_the_format_the_precursor_and_the_shots() {
    let text = mzml(&mut *open(msms().bytes()).unwrap());
    for has in [
        "MS:1001560",
        "MS:1001559",
        "MS:1000075",
        "MS:1000580",
        "name=\"laser shots\" value=\"1200\"",
        "accession=\"MS:1000529\" name=\"instrument serial number\" value=\"4321\"",
    ] {
        assert!(text.contains(has), "{has}");
    }
    // what broke the ion is not in the file: only the parent term
    assert!(text.contains("MS:1000044") && !text.contains("MS:1000133"));
    let ion = text.split("selected ion m/z\" value=\"").nth(1).unwrap();
    assert!(ion.starts_with("1444"), "{}", &ion[..20]);
    assert!(!mzml(&mut *open(ms().bytes()).unwrap()).contains("<precursor"));
}

#[test]
fn the_method_says_the_calibration_in_use() {
    let m = open(msms().bytes()).unwrap().method(0).unwrap();
    assert!(m.contains("30000, 0.000004, -0.002, 1444"), "{m}");
    assert!(m.contains("\"sciex-t2d\"") && m.contains("4321"), "{m}");
}

/// Of a file cut at any length: an error with a key, or the first points of the spectrum with the loss said.
#[test]
fn a_cut_file_gives_the_points_before_the_cut_and_says_so() {
    let f = ms();
    let whole = f.bytes();
    let (mz, y) = want(&f);
    let mut partial = 0;
    for (n, blank) in (0..whole.len() - 28).flat_map(|n| [(n, false), (n, true)]) {
        let mut copy = whole[..n].to_vec();
        if blank {
            // a copy of the right length that was not written to its end
            copy.resize(whole.len(), 0);
        }
        match open(copy) {
            Err(e) => assert!(e.contains("err.file."), "{n}: {e}"),
            Ok(mut l) => {
                let s = l.scan(0, 0).unwrap();
                assert_eq!(s.intensity, y[..s.intensity.len()], "{n}");
                assert_eq!(s.mz.len(), s.intensity.len());
                assert!(s.mz.len() <= mz.len());
                let lost = l.losses(0).unwrap();
                assert_eq!((l.missing(0), lost.cause), (1, TRUNCATED), "{n}");
                partial += usize::from(s.mz.len() < mz.len());
            }
        }
    }
    assert!(partial > 40, "{partial}");
}

/// A copy that lacks only the checksum of the counts, or a part of it, holds every point: they are given, with the notice.
#[test]
fn a_copy_without_its_last_bytes_keeps_every_point() {
    let f = msms();
    let whole = f.bytes();
    let end = whole.len() - 28;
    let mut blank = whole.clone();
    blank[end - 4..].fill(0);
    let short = (1..=4).map(|n| whole[..end - n].to_vec());
    for (k, copy) in short.chain([blank]).enumerate() {
        let mut l = open(copy).unwrap();
        assert_eq!(l.scan(0, 0).unwrap().intensity, want(&f).1, "{k}");
        assert_eq!(l.losses(0).unwrap().cause, TRUNCATED, "{k}");
    }
}

#[test]
fn a_damaged_file_is_refused_with_its_key() {
    let good = ms().bytes();
    let with = |at: usize, v: &[u8]| {
        let mut b = good.clone();
        b[at..at + v.len()].copy_from_slice(v);
        open(b).err().unwrap_or_default()
    };
    let nan = f64::NAN.to_le_bytes();
    for (what, e) in [
        ("equation", with(0x15C, &[2, 0])),
        ("slope", with(0x160 + 8, &nan)),
        ("step", with(0xD8, &0f64.to_le_bytes())),
        ("start", with(0xD0, &nan)),
        ("points", with(0xC8, &601i32.to_le_bytes())),
        ("fewer points", with(0xC8, &599i32.to_le_bytes())),
        ("negative size", with(0xCC, &(-1i32).to_le_bytes())),
        ("counts", with(DATA + 60, &[0xFF; 8])),
    ] {
        assert!(e.contains("err.file.t2dDamaged"), "{what}: {e}");
    }
    // the first bytes are not those of the format: a file of another kind
    assert!(with(0, &[0; 8]).contains("err.file.notThisFormat"));
}
