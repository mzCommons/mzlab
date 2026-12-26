//! The reader of the IONTOF files (docs/agenti/iontof.md) on invented files: the same run as raw data, analysis and data set gives the same ions.
#![cfg(feature = "iontof")]

mod common_iontof;
#[path = "shared/reader_text.rs"]
mod reader_text;

use common_iontof as io;
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

fn read(name: &str, b: Vec<u8>) -> Result<Box<dyn Reader>> {
    let fs = FileSet {
        members: vec![Member {
            name: format!("lab/{name}"),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito())
}

/// The points above zero.
fn peaks(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    peaks_of(l, 0, k)
}

fn peaks_of(l: &mut dyn Reader, c: usize, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(c, k).unwrap();
    let y = s
        .wide
        .unwrap_or_else(|| s.intensity.iter().map(|&v| f64::from(v)).collect());
    s.mz.into_iter().zip(y).filter(|p| p.1 != 0.0).collect()
}

fn mz(channel: f64) -> f64 {
    ((channel - io::K0) / io::SF).powi(2)
}

fn near(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let close = |p: (&(f64, f64), &(f64, f64))| (p.0 .0 - p.1 .0).abs() < 1e-9 && p.0 .1 == p.1 .1;
    a.len() == b.len() && a.iter().zip(b).all(close)
}

#[test]
fn a_raw_run_gives_the_ions_of_each_scan_with_the_shift_of_their_column() {
    let mut l = read("raw.itm", io::itm()).unwrap();
    assert_eq!(l.format().id(), "iontof");
    let ix = l.index(0).unwrap().to_vec();
    // the fourth scan was starting: it is not there
    assert_eq!(
        ix.iter().map(|e| e.tic).collect::<Vec<_>>(),
        [5.0, 2.0, 3.0]
    );
    assert_eq!((ix[1].livello, ix[1].polarita), (1, -1));
    assert!((ix[1].rt * 60.0 - 2.05).abs() < 1e-9, "{}", ix[1].rt);
    let want = [(90_000.0, 3.0), (200_100.0, 1.0), (250_000.0, 1.0)];
    let want = want.map(|(c, y)| (mz(c), y));
    let have = peaks(&mut *l, 0);
    assert!(near(&have, &want), "{have:?}");
    // a peak starts and ends at zero
    let s = l.scan(0, 0).unwrap();
    assert_eq!((s.mz.len(), s.intensity[0], s.profile), (9, 0.0, true));
    let field = &l.scan_header(0, 0).unwrap()[0];
    assert_eq!(field.valore, "-8 to +8");
}

#[test]
fn analysis_and_data_set_have_the_same_ions_as_the_raw_run() {
    for (name, b) in [("scans.ita", io::ita(true)), ("set.itmx", io::itmx())] {
        let mut l = read(name, b).unwrap();
        let ix = l.index(0).unwrap().to_vec();
        assert_eq!(
            ix.iter().map(|e| e.tic).collect::<Vec<_>>(),
            [5.0, 2.0, 3.0]
        );
        assert!((ix[2].rt * 60.0 - 3.2).abs() < 1e-9, "{name}: {}", ix[2].rt);
        assert_eq!(ix[0].polarita, -1);
        let have = peaks(&mut *l, 1);
        // bins of two channels
        let want = [(mz(90_002.0), 1.0), (mz(200_100.0), 1.0)];
        assert!(near(&have, &want), "{name}: {have:?}");
        let tic = l.chromatogram(0, "TIC").unwrap();
        assert_eq!(tic.intensity, [5.0, 2.0, 3.0]);
    }
}

#[test]
fn a_file_with_the_total_alone_is_one_spectrum() {
    for (name, b) in [("total.ita", io::ita(false)), ("view.itax", io::itax())] {
        let mut l = read(name, b).unwrap();
        let ix = l.index(0).unwrap();
        assert_eq!((ix.len(), ix[0].tic), (1, 10.0), "{name}");
        assert!(l.chromatograms(0).unwrap().is_empty());
        assert_eq!(peaks(&mut *l, 0)[0], (mz(90_000.0), 3.0));
    }
}

#[test]
fn the_orbitrap_spectra_have_their_masses_and_the_ion_that_was_chosen() {
    let files = [
        ("orbitrap.itm", io::orbitrap_itm(), [3.0, 6.0]),
        ("orbitrap.itmx", io::orbitrap_itmx(), [0.0, 1.6]),
    ];
    for (name, b, seconds) in files {
        let mut l = read(name, b).unwrap();
        let ix = l.index(0).unwrap().to_vec();
        for (e, t) in ix.iter().zip(seconds) {
            assert!((e.rt * 60.0 - t).abs() < 1e-9, "{name}: {}", e.rt);
        }
        let of = |e: &mzlab_core::readers::ScanEntry| (e.livello, e.polarita, e.precursore);
        assert_eq!(of(&ix[0]), (2, 1, Some(212.5)), "{name}");
        for (k, lines) in io::LINES.iter().enumerate() {
            let want: Vec<_> = lines.iter().map(|l| (io::line_mz(l.0), l.1)).collect();
            assert!(near(&peaks(&mut *l, k), &want), "{name} {k}");
        }
        let text = mzml(&mut *l);
        for t in ["MS:1000484", "MS:1000422", "value=\"212.5\"", "MS:1000402"] {
            assert!(text.contains(t), "{name}: {t}");
        }
    }
}

#[test]
fn a_run_with_both_analysers_is_two_samples_and_the_image_has_its_pixels() {
    // the raw run has the clock when the last spectrum was over: 5.35 s, two spectra of 1.6 s before
    for (name, b, alone, start) in [
        ("both.itm", io::both_itm(), io::itm(), 2.15),
        ("both.itmx", io::both_itmx(), io::itmx(), 0.0),
    ] {
        let mut l = read(name, b).unwrap();
        let names: Vec<_> = l.samples().iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, [format!("{name} TOF"), format!("{name} Orbitrap")]);
        let mut one = read(name, alone).unwrap();
        for k in 0..io::SCANS.len() {
            assert_eq!(peaks(&mut *l, k), peaks(&mut *one, k), "{name} {k}");
        }
        let ix = l.index(1).unwrap().to_vec();
        assert_eq!(ix.len(), io::LINES.len(), "{name}");
        for (k, lines) in io::LINES.iter().enumerate() {
            let want: Vec<_> = lines.iter().map(|l| (io::line_mz(l.0), l.1)).collect();
            assert!(near(&peaks_of(&mut *l, 1, k), &want), "{name} {k}");
            assert!(
                (ix[k].rt * 60.0 - start - 1.6 * k as f64).abs() < 1e-9,
                "{name} {k} {}",
                ix[k].rt * 60.0
            );
            let s = l.scan(1, k).unwrap();
            let place = l.scan_extra(1, k, &s).params;
            let place: Vec<_> = place.iter().map(|p| p.1.as_str()).collect();
            assert_eq!(place, [(k + 1).to_string().as_str(), "1"], "{name}");
        }
    }
}

#[test]
fn the_mzml_has_the_date_and_not_the_path_of_the_laboratory() {
    for (name, b) in [("raw.itm", io::itm()), ("set.itmx", io::itmx())] {
        let text = mzml(&mut *read(name, b).unwrap());
        assert!(text.contains("2020-01-02T03:04:05Z"), "{name}");
        assert!(!text.contains("C:\\data"), "{name}");
        assert!(text.contains("SurfaceLab 7.0"), "{name}");
    }
}

#[test]
fn a_file_without_spectra_and_another_file_say_why() {
    let e = read("view.itax", io::itax_without_spectra()).err().unwrap();
    assert_eq!(e.key, "err.file.iontofNoSpectra");
    let e = read("x.ita", b"ITStrF01".to_vec()).err().unwrap();
    assert_eq!(e.key, "err.file.iontofDamaged");
    let e = read("x.ita", b"another program".to_vec()).err().unwrap();
    assert_eq!(e.key, "err.file.notThisFormat");
}

#[test]
fn a_run_cut_short_keeps_the_scans_before_the_cut() {
    let b = io::itm();
    let whole = peaks(&mut *read("raw.itm", b.clone()).unwrap(), 0);
    let kept = (b.len() / 2..b.len())
        .step_by(97)
        .filter_map(|n| read("raw.itm", b[..n].to_vec()).ok())
        .filter(|l| l.samples()[0].scansioni > 0)
        .filter_map(|mut l| l.scan(0, 0).ok().map(|_| peaks(&mut *l, 0)))
        .inspect(|p| assert_eq!(p.iter().map(|p| p.1).sum::<f64>(), 5.0))
        .filter(|p| p.len() == whole.len())
        .count();
    assert!(kept > 0);
}
