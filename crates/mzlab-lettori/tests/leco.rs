//! The reader of `.peg` and `.smp` files (docs/agenti/leco.md) on runs made in the test: integer masses, GCxGC, profiles, cut and damaged files. Invented numbers only.
#![cfg(feature = "leco")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_leco;

use common_leco::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, CUT_END, TRUNCATED};
use reader_text::mzml;

fn open(name: &str, b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
    with_limits(name, b, Limits::sito())
}

fn with_limits(name: &str, b: Vec<u8>, limits: Limits) -> Result<Box<dyn Reader>, String> {
    let fs = FileSet {
        members: vec![Member {
            name: format!("day/{name}"),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &limits).map_err(|e| e.to_string())
}

fn header(l: &mut dyn Reader, name: &str) -> Option<String> {
    let all = l.scan_header(0, 0).unwrap();
    all.into_iter().find(|f| f.name == name).map(|f| f.valore)
}

/// Every spectrum of `l` against the matrix of `run`, of which the file holds the first `masses` rows.
fn same_matrix(l: &mut dyn Reader, run: &Peg, masses: usize) {
    let rows = l.index(0).unwrap().to_vec();
    assert_eq!(rows.len(), run.spectra);
    for (k, row) in rows.iter().enumerate() {
        let seconds = run.delay + k as f64 / run.rate;
        assert!((row.rt - seconds / 60.0).abs() < 1e-12);
        let want: Vec<(f64, f64)> = (0..masses)
            .map(|m| (f64::from(run.first) + m as f64, run.counts(m, k)))
            .filter(|p| p.1 > 0.0)
            .collect();
        let s = l.scan(0, k).unwrap();
        assert_eq!((s.profile, s.level, s.polarity), (false, 1, 1));
        let y = s.intensity.iter().map(|&y| f64::from(y));
        let got: Vec<(f64, f64)> = s.mz.iter().copied().zip(y).collect();
        assert_eq!(got, want, "spectrum {k}");
        assert_eq!(row.tic, want.iter().map(|p| p.1).sum::<f64>());
        let top = want.iter().fold(0.0, |t: f64, p| t.max(p.1));
        assert_eq!(row.base_peak, Some(top));
    }
}

#[test]
fn a_peg_gives_every_spectrum_of_its_matrix() {
    let readings = Peg {
        status: 14,
        ..peg()
    };
    let off = Peg {
        modulation: Some((3.0, false)),
        ..peg()
    };
    for run in [peg(), old(), gcxgc(), readings, off] {
        let mut l = open("run.PEG", run.bytes()).unwrap();
        assert_eq!(l.format().id(), "leco");
        assert_eq!(l.samples()[0].name, "run.PEG");
        same_matrix(&mut *l, &run, run.masses);
        assert!(!l.losses(0).unwrap().partial());
        let period = run.modulation.filter(|p| p.1).map(|p| p.0.to_string());
        assert_eq!(header(&mut *l, "modulation time"), period);
        assert_eq!(header(&mut *l, "detector voltage").unwrap(), "1500");
    }
}

#[test]
fn the_smp_of_an_older_chromatof_is_the_peg_inside_it() {
    let run = gcxgc();
    let mut l = open("run.smp", run.smp()).unwrap();
    same_matrix(&mut *l, &run, run.masses);
}

#[test]
fn a_copy_in_text_mode_is_read_as_the_file_it_was() {
    let run = peg();
    let mut b = run.bytes();
    let lines = b.iter().filter(|&&x| x == b'\n').count();
    assert!(lines > 8, "{lines}");
    b = b
        .iter()
        .flat_map(|&x| [b'\r', x].into_iter().skip(usize::from(x != b'\n')))
        .collect();
    let mut l = open("run.peg", b).unwrap();
    same_matrix(&mut *l, &run, run.masses);
}

#[test]
fn a_cut_peg_keeps_the_masses_it_has_and_says_it_is_cut() {
    let run = peg();
    let b = run.bytes();
    let data = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize + 4;
    let row = 2 * run.spectra;
    let cut = b[..data + 5 * row + 7].to_vec();
    let mut l = open("run.peg", cut).unwrap();
    same_matrix(&mut *l, &run, 5);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.partial(), lost.cause), (true, TRUNCATED));
    assert_eq!(header(&mut *l, "masses").unwrap(), "12");
    assert_eq!(header(&mut *l, "masses in the file").unwrap(), "5");
    // only the end after the matrix is lost
    let mut l = open("run.peg", b[..b.len() - 3].to_vec()).unwrap();
    same_matrix(&mut *l, &run, run.masses);
    assert_eq!(l.losses(0).unwrap().cause, TRUNCATED);
    // nothing of the matrix is left
    let e = open("run.peg", b[..data + 7].to_vec()).err().unwrap();
    assert!(e.contains("err.file.lecoDamaged"), "{e}");
}

/// A copy with the right length whose end is zeros is a cut one: the date at the end of the run says it, alone and inside a `.smp`.
#[test]
fn a_peg_whose_end_is_blank_is_told_as_a_cut_one() {
    let run = peg();
    for (name, whole) in [("run.peg", run.bytes()), ("run.smp", run.smp())] {
        let end = whole.iter().rposition(|v| *v != 0).unwrap();
        for zeros in [40, 200, 500] {
            let mut b = whole.clone();
            b[end - zeros..].fill(0);
            let mut l = open(name, b).unwrap();
            let lost = l.losses(0).unwrap();
            assert_eq!((lost.partial(), lost.cause), (true, TRUNCATED), "{name}");
            let held = header(&mut *l, "masses in the file");
            let held = held.map_or(run.masses, |n| n.parse().unwrap());
            same_matrix(&mut *l, &run, held);
        }
        let mut l = open(name, whole).unwrap();
        assert!(!l.losses(0).unwrap().partial(), "{name}");
    }
}

/// Spectrum `k` of `l` against the points of the run, over the bins of `range`; the others are zero.
fn same_points(l: &mut dyn Reader, want: &[f64], k: usize, range: std::ops::Range<usize>) {
    let s = l.scan_profile(0, k).unwrap().unwrap();
    assert!(s.profile);
    assert_eq!(s.mz.len(), want.len());
    for (i, (&y, &w)) in s.intensity.iter().zip(want).enumerate() {
        let w = if range.contains(&i) { w } else { 0.0 };
        assert!((f64::from(y) - w).abs() <= 1e-6 * w, "{k} {i} {y} {w}");
        assert!((s.mz[i] - Smp::mz(i)).abs() < 1e-9);
    }
}

#[test]
fn the_profiles_of_a_newer_smp_are_the_sums_of_their_products() {
    for (spectra, bins) in [(230, 420), (60, 90), (100, 133)] {
        let run = Smp {
            spectra,
            bins,
            ..profiles()
        };
        let points = run.points();
        let mut l = open("run.smp", run.bytes()).unwrap();
        let rows = l.index(0).unwrap().to_vec();
        assert_eq!(rows.len(), spectra);
        for (k, want) in points.iter().enumerate() {
            assert!((rows[k].rt - Smp::time(k)).abs() < 1e-12);
            assert_eq!(rows[k].tic, want.iter().sum::<f64>());
            same_points(&mut *l, want, k, 0..bins);
        }
        assert!(!l.losses(0).unwrap().partial());
    }
}

#[test]
fn a_spectrum_of_a_newer_smp_has_the_peaks_of_its_profile() {
    let run = profiles();
    let points = &run.points()[140];
    let mut l = open("run.smp", run.bytes()).unwrap();
    let s = l.scan(0, 140).unwrap();
    assert!(!s.profile && s.mz.len() < 60, "{}", s.mz.len());
    let half = (Smp::mz(1) - Smp::mz(0)) / 2.0;
    for top in [60, 193, 326] {
        let near = |i: &usize| (s.mz[*i] - Smp::mz(top)).abs() < half;
        let i = (0..s.mz.len()).find(near).unwrap();
        // the area: more than the highest point, never more than the points around it
        let around: f64 = points[top - 30..top + 31].iter().sum();
        let area = f64::from(s.intensity[i]);
        assert!(area > 1.5 * points[top] && area <= around, "{top} {area}");
    }
    // the slow side of a peak is not a second one: gaps this small are read as high resolution
    let step = Smp::mz(1) - Smp::mz(0);
    for k in 0..run.spectra {
        let s = l.scan(0, k).unwrap();
        assert!(s.mz.windows(2).all(|w| w[1] - w[0] >= 3.9 * step), "{k}");
    }
    // a file of integer masses has no profile
    let mut l = open("run.peg", peg().bytes()).unwrap();
    assert!(l.scan_profile(0, 0).unwrap().is_none());
}

#[test]
fn a_cut_smp_keeps_the_spectra_it_has_and_counts_the_others() {
    let run = profiles();
    let points = run.points();
    let (b, data, end) = run.parts();
    // two rows of tiles (0..100, 100..230) and three columns: cut in the fourth tile, the second of the first row is whole
    let mut l = open("run.smp", b[..data + (end - data) / 2 + 9].to_vec()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 230);
    same_points(&mut *l, &points[20], 20, 0..266);
    let lost = l.losses(0).unwrap();
    assert_eq!(
        (lost.declared, lost.read, lost.cause),
        (230, 230, TRUNCATED)
    );
    assert!(lost.partial());
    assert_eq!(header(&mut *l, "spectra with every mass").unwrap(), "0");
    // cut in the last tile: the first row is whole
    let mut l = open("run.smp", b[..end - 1].to_vec()).unwrap();
    assert_eq!(header(&mut *l, "spectra with every mass").unwrap(), "100");
    assert_eq!(l.losses(0).unwrap().shown_cause(), CUT_END);
    same_points(&mut *l, &points[99], 99, 0..420);
    same_points(&mut *l, &points[100], 100, 0..266);
    // cut in the second tile: the second row has nothing
    let mut l = open("run.smp", b[..data + (end - data) / 6 + 40].to_vec()).unwrap();
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (100, 130));
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.shown()), (230, 100, 130));
    // cut after the tiles
    let l = open("run.smp", b[..end].to_vec())
        .unwrap()
        .losses(0)
        .unwrap();
    assert!(!l.partial());
}

#[test]
fn a_damaged_tile_loses_its_spectra_and_no_other() {
    let run = profiles();
    let (mut b, _, end) = run.parts();
    for x in &mut b[end - 60..end - 20] {
        *x ^= 0x5A;
    }
    via_session::loses_the_same(|| open("run.smp", b.clone()).unwrap());
    let points = run.points();
    let mut l = open("run.smp", b).unwrap();
    same_points(&mut *l, &points[50], 50, 0..420);
    assert_eq!(l.index(0).unwrap().len(), 100);
    let losses = l.losses(0).unwrap();
    assert_eq!(
        (losses.declared, losses.read, losses.cause),
        (230, 100, mzlab_core::readers::SPECTRUM_DAMAGED)
    );
    for (k, line) in points.iter().take(100).enumerate() {
        same_points(&mut *l, line, k, 0..420);
    }
    assert_eq!(l.scan(0, 100).unwrap_err().key, "error.badIndex");
    assert_eq!(l.missing(0), 130);
}

#[test]
fn smp_refuses_a_run_without_any_usable_row() {
    let (mut b, data, _) = profiles().parts();
    b[data + 8..data + 12].copy_from_slice(&f32::NAN.to_le_bytes());
    let index = 200 + 400 + 16 * 230;
    let at = index + 3 * 12 + 4;
    let second = 200 + u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
    b[second + 8..second + 12].copy_from_slice(&f32::NAN.to_le_bytes());
    let error = open("run.smp", b).err().unwrap();
    assert!(error.contains("err.file.lecoDamaged"), "{error}");
}

#[test]
fn a_file_of_another_kind_is_refused_by_name() {
    for name in ["run.peg", "run.smp"] {
        let e = open(name, vec![1; 400]).err().unwrap();
        assert!(e.contains("err.file.notThisFormat"), "{e}");
    }
    let two = Peg {
        segments: 2,
        ..peg()
    };
    let e = open("run.peg", two.bytes()).err().unwrap();
    assert!(e.contains("err.file.lecoDamaged"), "{e}");
}

#[test]
fn the_mzml_names_the_maker_the_time_and_the_modulator() {
    let text = mzml(&mut *open("run.peg", gcxgc().bytes()).unwrap());
    for want in [
        "MS:1003973",
        "MS:1000776",
        "MS:1001803",
        "MS:1001799",
        "MS:1000389",
        "version=\"4.44.0.0\"",
        "startTimeStamp=\"2012-04-01T06:00:00\"",
        "name=\"modulation time (s)\" value=\"3\"",
        "MS:1000127",
    ] {
        assert!(text.contains(want), "{want}");
    }
    let text = mzml(&mut *open("run.smp", profiles().bytes()).unwrap());
    for want in [
        "MS:1001800",
        "version=\"5.20.1.0\"",
        "startTimeStamp=\"2021-01-02T03:04:05Z\"",
        "MS:1000127",
        "MS:1000035",
    ] {
        assert!(text.contains(want), "{want}");
    }
}

/// A Pegasus has unit resolution: named as a time of flight, its traces would be cut at 10 ppm around masses that are whole numbers.
#[test]
fn a_run_is_not_taken_for_high_resolution() {
    for (name, bytes) in [("run.peg", peg().bytes()), ("run.smp", profiles().bytes())] {
        let text = mzml(&mut *open(name, bytes).unwrap());
        let guess = mzlab_core::scantable::HrGuess::of_head(text.as_bytes());
        assert!(!guess.hr("TOF MS"), "{name}");
        assert!(text.contains("value=\"TOF\""), "{name}");
        assert!(!text.contains("HRMS"), "{name}");
    }
}

#[test]
fn smp_checks_the_live_set_not_just_the_largest_buffer() {
    let b = profiles().bytes();
    let row = 130 * 420 * 8;
    assert!(b.len() < row);
    let limits = Limits {
        byte: row as u64,
        ..Limits::sito()
    };
    assert!(with_limits("run.smp", b.clone(), limits).is_err());
    // The decoded row, index and probes fit, but centroiding them also needs scratch.
    let limits = Limits {
        byte: 650_000,
        ..Limits::sito()
    };
    assert!(with_limits("run.smp", b, limits).is_err());
}

#[test]
fn smp_omits_a_bad_summary_without_shifting_times_or_ids() {
    let mut b = profiles().bytes();
    let mut good = open("run.smp", b.clone()).unwrap();
    let next = good.index(0).unwrap()[11].clone();
    let offset = 200 + 400 + 10 * 16;
    b[offset..offset + 8].copy_from_slice(&1e30f64.to_le_bytes());
    via_session::loses_the_same(|| open("run.smp", b.clone()).unwrap());
    let mut l = open("run.smp", b).unwrap();
    assert_eq!(l.samples()[0].scansioni, 229);
    let e = &l.index(0).unwrap()[10];
    assert_eq!((&e.id, e.rt, e.tic), (&next.id, next.rt, next.tic));
    assert_eq!(l.chromatogram(0, "TIC").unwrap().time[10], next.rt);
    same_points(&mut *l, &profiles().points()[11], 10, 0..420);
    assert_eq!(l.missing(0), 1);
    assert_eq!(
        l.losses(0).unwrap().cause,
        mzlab_core::readers::SPECTRUM_DAMAGED
    );
}

#[test]
fn smp_rejects_nonfinite_steps_even_in_partial_rows() {
    for step in [f32::NAN, f32::INFINITY] {
        let (mut b, data, end) = profiles().parts();
        b[data + 8..data + 12].copy_from_slice(&step.to_le_bytes());
        b.truncate(end - 1);
        let mut l = open("run.smp", b).unwrap();
        assert_eq!(l.index(0).unwrap()[0].id, "scan=101");
        assert_eq!(l.losses(0).unwrap().read, 130);
        same_points(&mut *l, &profiles().points()[100], 0, 0..266);
    }
}

#[test]
fn profile_text_repair_checks_products_even_when_the_index_is_unchanged() {
    let run = Smp {
        spectra: 1,
        bins: 32,
        ..profiles()
    };
    for (count, step, copied) in [(3u32, [10, 10, 10, 63], true), (4, [13, 10, 13, 10], false)] {
        let (mut bytes, data, _) = run.parts();
        // One zero spectrum, one tile, two single-word zero vectors per product.
        bytes[data - 40..data - 24].fill(0);
        bytes[data - 24..data - 20].copy_from_slice(&count.to_le_bytes());
        let end = (data - 200) as u64 + 20 * u64::from(count);
        bytes[data - 8..data].copy_from_slice(&end.to_le_bytes());
        bytes.truncate(data);
        assert!(!bytes.contains(&b'\n'));
        for _ in 0..count {
            bytes.extend(1u32.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            bytes.extend(step);
        }
        for _ in 0..2 * count {
            bytes.extend(15u32.to_le_bytes());
        }
        bytes.extend([5; 100]);
        if copied {
            bytes = bytes
                .into_iter()
                .flat_map(|x| [b'\r', x].into_iter().skip(usize::from(x != b'\n')))
                .collect();
        }
        let mut reader = open("run.smp", bytes).unwrap();
        assert_eq!(
            reader.losses(0).unwrap().cause == mzlab_core::readers::TEXT_COPY,
            copied
        );
        assert_eq!(reader.index(0).unwrap().len(), 1);
        let scan = reader.scan_profile(0, 0).unwrap().unwrap();
        assert_eq!(scan.intensity, vec![0.0; run.bins]);
        assert_eq!(scan.mz.len(), run.bins);
        for (i, &mass) in scan.mz.iter().enumerate() {
            assert!((mass - Smp::mz(i)).abs() < 1e-9);
        }
    }
}
