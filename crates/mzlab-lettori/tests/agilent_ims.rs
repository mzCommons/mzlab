//! An Agilent ion-mobility `.d` (docs/agenti/agilent-ims.md): a frame is one spectrum, and in the mzML each point keeps the drift time of its bin.
//! Synthetic folder, invented numbers.
#![cfg(feature = "agilent")]

use mzlab_core::error::Error;
use mzlab_core::mzml::{self, Item, Mobility, Spectrum};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_ims;
mod common_shell;
use common_ims::*;
use common_shell::mobility_units;

fn try_open(m: &Members) -> Result<Box<dyn Reader>, Error> {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    let members = m.iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop())
}

fn open(m: &Members) -> Box<dyn Reader> {
    try_open(m).unwrap()
}

fn part<'a>(m: &'a mut Members, name: &str) -> &'a mut Vec<u8> {
    let of = |n: &str| n.ends_with(&format!("/{name}"));
    &mut m.iter_mut().find(|(n, _)| of(n)).unwrap().1
}

fn written(l: &mut dyn Reader) -> (String, Vec<(Spectrum, Option<Mobility>)>) {
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut out, &mut |_, _| {}).unwrap();
    let (mut spectra, mut mob) = (Vec::new(), None);
    mzml::parse(&out[..], |it| match it {
        Item::Mobility(m) => mob = Some(m),
        Item::Spectrum(s) => spectra.push((s, mob.take())),
        _ => {}
    })
    .unwrap();
    (String::from_utf8(out).unwrap(), spectra)
}

fn counts(s: &Spectrum) -> Vec<(f64, f64)> {
    let all = (0..s.mz.len()).map(|i| (s.mz[i], s.intensity_f64(i)));
    all.filter(|p| p.1 > 0.0).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a / b - 1.0).abs() < 1e-9
}

#[test]
fn a_frame_is_one_spectrum_with_the_mean_calibration_of_the_run() {
    let mut l = open(&folder(&frames(), 1));
    assert_eq!(l.format().id(), "agilent-d");
    let ix = l.index(0).unwrap().to_vec();
    let of = |k: usize| (ix[k].rt, ix[k].livello, ix[k].precursore, ix[k].polarita);
    assert_eq!(ix.len(), 4);
    assert_eq!(of(0), (0.5, 1, None, -1));
    assert_eq!(of(1), (0.6, 2, Some((mz(0) + mz(POINTS)) / 2.0), -1));
    assert_eq!(of(3), (0.8, 2, Some(400.0), -1));
    for (k, f) in frames().iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert!(s.profile);
        let want: Vec<(f64, f64)> = f.sum().iter().map(|(i, y)| (mz(*i), *y as f64)).collect();
        let got = counts(&s);
        assert_eq!(got.len(), want.len(), "frame {k}");
        for (g, w) in got.iter().zip(&want) {
            assert!(close(g.0, w.0) && g.1 == w.1, "frame {k}: {g:?} {w:?}");
        }
        // the ion current of the list is the one of the points on screen, also where the stored sum has a few counts more
        assert_eq!(ix[k].tic, want.iter().map(|w| w.1).sum::<f64>());
        // each run of counts has a zero on both sides, but for the last point of the axis, which has none after it
        assert!(s.mz.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(
            (s.intensity_f64(0), s.intensity_f64(s.mz.len() - 1)),
            (0.0, 3.0)
        );
    }
}

#[test]
fn every_point_carries_the_drift_time_of_its_bin() {
    let mut l = open(&folder(&frames(), 1));
    let (text, spectra) = written(&mut *l);
    assert_eq!(spectra.len(), 4);
    assert_eq!(text.matches("\"MS:1003007\"").count(), 4);
    assert!(text.contains("name=\"raw ion mobility array\" value=\"\" unitCvRef=\"UO\" unitAccession=\"UO:0000028\" unitName=\"millisecond\""));
    for (k, ((s, m), f)) in spectra.iter().zip(frames()).enumerate() {
        let shown = l.scan(0, k).unwrap();
        assert_eq!((&s.mz, counts(s)), (&shown.mz, counts(&shown)), "frame {k}");
        let m = m.as_ref().expect("a mobility");
        assert_eq!(m.unit, "ms");
        let drift = m.values.as_ref().expect("one drift time per point");
        let (x, y) = m.apart.as_ref().expect("points at the same m/z");
        let mut got: Vec<(u64, u64, i64)> = Vec::new();
        for i in (0..x.len()).filter(|&i| y[i] > 0.0) {
            let at = |v: f64| (v * 1e6).round() as u64;
            got.push((at(drift[i]), at(x[i]), y[i] as i64));
        }
        let mut want = Vec::new();
        for (n, p) in f.bins.iter().enumerate() {
            let at = |v: f64| (v * 1e6).round() as u64;
            want.extend(
                p.iter()
                    .map(|p| (at(n as f64 * PERIOD), at(mz(p.0)), i64::from(p.1))),
            );
        }
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want, "frame {k}");
    }
}

#[test]
fn an_all_ions_frame_has_the_window_of_the_whole_range() {
    let (text, _) = written(&mut *open(&folder(&frames(), 1)));
    let all: Vec<&str> = text.split("<spectrum ").skip(1).collect();
    let value = |s: &str, name: &str| -> f64 {
        let tail = s
            .split_once(&format!("name=\"{name}\" value=\""))
            .unwrap()
            .1;
        tail.split_once('"').unwrap().0.parse().unwrap()
    };
    let (lo, hi) = (mz(0), mz(POINTS));
    assert!(close(
        value(all[1], "isolation window target m/z"),
        (lo + hi) / 2.0
    ));
    for name in [
        "isolation window lower offset",
        "isolation window upper offset",
    ] {
        assert!(close(value(all[1], name), (hi - lo) / 2.0), "{name}");
    }
    assert!(all[1].contains("MS:1000422") && !all[1].contains("<selectedIon"));
    // a selective method isolates an ion: a frame of it that names none gets no window
    let mut m = folder(&frames(), 1);
    let xml = part(&mut m, "IMSFrameMeth.xml");
    let selective = String::from_utf8_lossy(xml).replace("<FragOpMode>8<", "<FragOpMode>2<");
    *xml = selective.into_bytes();
    let mut l = open(&m);
    assert_eq!(l.index(0).unwrap()[1].precursore, None);
    assert_eq!(written(&mut *l).0.matches("<precursorList").count(), 1);
}

#[test]
fn the_isolated_ion_has_its_window_and_energy() {
    let (text, _) = written(&mut *open(&folder(&frames(), 1)));
    let last = text.rsplit("<spectrum ").next().unwrap();
    for (name, v) in [
        ("isolation window target m/z", "400"),
        ("isolation window lower offset", "1.25"),
        ("isolation window upper offset", "1.25"),
        ("collision energy", "22.5"),
    ] {
        assert!(
            last.contains(&format!("name=\"{name}\" value=\"{v}\"")),
            "{name}"
        );
    }
    assert_eq!(text.matches("<precursorList").count(), 2);
}

#[test]
fn a_multiplexed_gate_gives_the_spectra_without_drift_times_and_says_so() {
    let mut l = open(&folder(&frames(), 2));
    let (text, spectra) = written(&mut *l);
    assert!(spectra.iter().all(|(s, m)| m.is_none() && !s.mz.is_empty()));
    assert!(!text.contains("MS:1003007"));
    let method = l.method(0).unwrap();
    assert!(method.contains("drift times of a multiplexed gate"));
    let one = open(&folder(&frames(), 1)).method(0).unwrap();
    assert!(!one.contains("multiplexed gate"));
}

#[test]
fn the_files_that_are_not_read_are_named_once() {
    let method = open(&folder(&frames(), 1)).method(0).unwrap();
    assert!(method.contains("AcqData/MSPeak.bin"));
    assert!(!method.contains("MSMassCal[1].bin"), "a copy of before");
    assert!(method.contains("AcqData/IMSFrame.bin") && method.contains("AcqData/MSScan.bin"));
}

#[test]
fn a_copy_cut_short_keeps_the_whole_frames() {
    let whole = folder(&frames(), 1);
    // the points of the last frame, the records of its bins, or its record
    for (name, off) in [
        ("MSProfile.bin", 200),
        ("MSScan.bin", 700),
        ("IMSFrame.bin", 9),
    ] {
        let mut m = whole.clone();
        let b = part(&mut m, name);
        b.truncate(b.len() - off);
        let mut l = open(&m);
        let n = l.index(0).unwrap().len();
        assert_eq!((n, l.losses(0).unwrap().lost()), (3, 1), "{name}");
        let mut same = open(&whole);
        for k in 0..3 {
            let (a, b) = (l.scan(0, k).unwrap(), same.scan(0, k).unwrap());
            assert_eq!((a.mz, a.intensity), (b.mz, b.intensity), "{name}");
        }
    }
}

/// The end of a file is blank inside its last record: the frame keeps what is left of it, and is counted.
#[test]
fn a_frame_whose_record_ends_blank_is_said() {
    let whole = folder(&frames(), 1);
    for (name, zeros) in [("IMSFrame.bin", 2), ("IMSFrame.bin", 34)] {
        let mut m = whole.clone();
        let b = part(&mut m, name);
        let n = b.len();
        b[n - zeros..].fill(0);
        let mut l = open(&m);
        assert_eq!(l.index(0).unwrap().len(), 4, "{name} {zeros}");
        let lost = l.losses(0).unwrap();
        assert_eq!((lost.lost(), lost.cause), (1, "warn.agilent.damaged"));
        assert!(!l.scan(0, 3).unwrap().mz.is_empty());
    }
}

/// `MassCalOffset` of a frame is the place of its record in `MSMassCal.bin`. A record lost to a cut or to zeros, also one that keeps only its first
/// part, stays out of the mean and is said. With none left no frame has a mass: never the ones of `DefaultMassCal.xml` in silence.
#[test]
fn a_calibration_that_lost_records_is_said() {
    let whole = folder(&frames(), 1);
    let len = 72 + 84 * CAL.len();
    let note = |l: &mut dyn Reader| {
        l.method(0)
            .unwrap()
            .contains("the calibration of 2 of 4 frames")
    };
    let mut l = open(&whole);
    assert!(!note(&mut *l) && !l.losses(0).unwrap().partial());
    let first = |i: usize| (CAL[0].0 * (X0 + i as f64 * DX - CAL[0].1)).powi(2);
    // between the two records, after the slope of the second, inside its last value that is not zero
    for at in [156, 168, 191] {
        for blank in [false, true] {
            let mut m = whole.clone();
            let b = part(&mut m, "MSMassCal.bin");
            b.truncate(at);
            b.resize(if blank { len } else { at }, 0);
            let mut l = open(&m);
            assert!(note(&mut *l), "{at} {blank}");
            let losses = l.losses(0).unwrap();
            assert_eq!((losses.lost(), losses.cause), (0, "warn.agilent.massCal"));
            assert!(losses.partial());
            let s = l.scan(0, 0).unwrap();
            let want = frames()[0].sum();
            let got = counts(&s);
            assert_eq!(got.len(), want.len());
            assert!(got
                .iter()
                .zip(want.keys())
                .all(|(g, i)| close(g.0, first(*i))));
        }
    }
    for at in [0, 72, 80] {
        let mut m = whole.clone();
        let b = part(&mut m, "MSMassCal.bin");
        b.truncate(at);
        b.resize(len, 0);
        let e = open(&m).scan(0, 0).unwrap_err();
        assert_eq!(e.key, "err.file.agilentCalibration", "{at}");
    }
    // a run whose frames have no record of their own is whole without the file
    let mut m = whole.clone();
    m.retain(|(n, _)| !n.contains("MSMassCal"));
    let b = part(&mut m, "IMSFrame.bin");
    let row = (b.len() - 100) / frames().len();
    for r in b[100..].chunks_exact_mut(row) {
        r[row - 10..row - 2].fill(0);
    }
    let mut l = open(&m);
    assert!(!l.scan(0, 0).unwrap().mz.is_empty());
    assert!(!l.method(0).unwrap().contains("the calibration of"));
}

/// The PNNL PreProcessor drops the weak points and leaves `FrameTic` with their counts; the sum beside the bins is that of the ones left.
#[test]
fn a_reduced_run_opens_and_a_frame_without_a_bin_is_still_lost() {
    let mut few = frames();
    few.iter_mut().for_each(|f| f.stray.clear());
    let same = folder(&few, 1);
    few.iter_mut().for_each(|f| f.dropped = 5_000.0);
    let mut m = folder(&few, 1);
    let (mut l, mut full) = (open(&m), open(&same));
    assert_eq!(l.index(0).unwrap().len(), 4);
    assert_eq!(l.losses(0).unwrap().lost(), 0);
    assert_eq!(written(&mut *l).1.len(), 4);
    for k in 0..4 {
        let (a, b) = (l.scan(0, k).unwrap(), full.scan(0, k).unwrap());
        assert_eq!((a.mz, a.intensity), (b.mz, b.intensity));
        assert_eq!(l.index(0).unwrap()[k].tic, full.index(0).unwrap()[k].tic);
    }
    let b = part(&mut m, "MSScan.bin");
    b.truncate(b.len() - (b.len() - 296) / 28);
    let mut l = open(&m);
    assert_eq!(l.losses(0).unwrap().lost(), 1);
}

/// The first count of the last frame is changed, first in its sum and then in a bin.
#[test]
fn a_block_of_other_counts_is_damaged() {
    let whole = folder(&frames(), 1);
    // 70,000 as the sum and a bin of the last frame hold it
    let top = 70_000i32.to_le_bytes();
    let prof = part(&mut whole.clone(), "MSProfile.bin").clone();
    let bin = (0..prof.len() - 4)
        .rfind(|&i| prof[i..i + 4] == top)
        .unwrap();
    let mut m = whole.clone();
    part(&mut m, "MSProfile.bin")[bin] ^= 1;
    let mut l = open(&m);
    assert!((0..4).all(|k| l.scan(0, k).is_ok()));
    assert_eq!(l.losses(0).unwrap().lost(), 0);
    let (_, spectra) = written(&mut *l);
    let with = |x: &[(Spectrum, Option<Mobility>)]| x.iter().filter(|s| s.1.is_some()).count();
    assert_eq!((spectra.len(), with(&spectra)), (4, 3));
    let losses = l.losses(0).unwrap();
    assert_eq!((losses.declared, losses.read), (4, 3), "said once written");

    // the sum of the first frame: 70,000, 400 and 30 of three bins
    let sum = 70_430i32.to_le_bytes();
    let at = (0..prof.len() - 4)
        .find(|&i| prof[i..i + 4] == sum)
        .unwrap();
    let mut m = whole;
    part(&mut m, "MSProfile.bin")[at] ^= 1;
    let mut l = open(&m);
    assert_eq!(l.scan(0, 0).err().unwrap().key, "err.file.agilent");
    assert!((1..4).all(|k| l.scan(0, k).is_ok()));
    assert_eq!(l.losses(0).unwrap().lost(), 1);
}

#[test]
fn a_damaged_record_takes_its_frame_only() {
    let whole = folder(&frames(), 1);
    let left = |m: &Members| {
        let mut l = open(m);
        (l.index(0).unwrap().len(), l.losses(0).unwrap().lost())
    };
    // the method of the second frame, its second field of two bytes
    let mut m = whole.clone();
    let b = part(&mut m, "IMSFrame.bin");
    let row = (b.len() - 100) / 4;
    b[100 + row + 2] = 9;
    assert_eq!(left(&m), (3, 1));
    // a bin of the second frame says it is of the fourth: neither is whole
    let mut m = whole;
    let b = part(&mut m, "MSScan.bin");
    let row = (b.len() - 296) / 28;
    b[296 + 9 * row + 4] = 4;
    assert_eq!(left(&m), (2, 2));
}

#[test]
fn a_missing_file_is_named() {
    for name in [
        "IMSFrame.bin",
        "IMSFrame.xsd",
        "IMSFrameMeth.xml",
        "MSProfile.bin",
    ] {
        let mut m = folder(&frames(), 1);
        m.retain(|(n, _)| !n.ends_with(&format!("/{name}")));
        let e = try_open(&m).err().expect("refused");
        assert_eq!(e.key, "err.file.agilent");
        assert!(
            format!("{:?}", e.params).contains(name),
            "{name}: {:?}",
            e.params
        );
    }
}

#[test]
fn the_file_list_says_the_mobility_as_for_the_mzml() {
    let mut l = open(&folder(&frames(), 1));
    assert_eq!(mobility_units(&mut *l), [Some("ms"); 2]);
}
