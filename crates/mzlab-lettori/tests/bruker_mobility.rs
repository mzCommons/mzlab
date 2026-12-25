//! Ion mobility of a timsTOF run in the mzML: every point keeps the 1/K0 of its scan, and the spectrum the engine shows is their sum by m/z
//! (synthetic folder, invented numbers).
#![cfg(feature = "bruker")]

use mzlab_core::mzml::{self, Item, Mobility, Spectrum};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_sqlite;
use common_sqlite::pasef;

fn open((tdf, bin): (Vec<u8>, Vec<u8>)) -> Box<dyn Reader> {
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)];
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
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

/// 1/K0 of scan `n` by the constants of the folder.
fn k0(n: f64) -> f64 {
    let [c0, c1, c2, c3, c4, _, c6, c7, _, _] = pasef::TIMS;
    1.0 / (c6 + c7 / (c2 + (c3 - c2) / c1 * (n - c0 - c4)))
}

#[test]
fn every_point_carries_the_mobility_of_its_scan() {
    let mut l = open(pasef::folder_mobility(1, 4000, 1200, 2));
    let (text, spectra) = written(&mut *l);
    assert_eq!(spectra.len(), 121);
    let mut repeated = 0;
    for (k, (s, m)) in spectra.iter().enumerate() {
        let m = m.as_ref().expect("a mobility");
        let v = m.values.as_ref().expect("one mobility per point");
        // the points of the file, and the spectrum that opens again: each m/z once
        let own: Vec<f64> = (0..s.mz.len()).map(|i| s.intensity_f64(i)).collect();
        let (mz, y) = m.apart.clone().unwrap_or((s.mz.clone(), own.clone()));
        assert_eq!((m.unit, v.len(), y.len()), ("k0", mz.len(), mz.len()));
        assert!(mz.windows(2).all(|w| w[0] <= w[1]), "{}: m/z order", s.id);
        // equal m/z follow the ramp, whose mobility falls
        for i in 1..v.len() {
            if mz[i] == mz[i - 1] {
                assert!(v[i] < v[i - 1], "{}", s.id);
                repeated += 1;
            }
        }
        let shown = l.scan(0, k).unwrap();
        let want: Vec<f64> = (0..shown.mz.len())
            .map(|i| shown.intensity_f64(i))
            .collect();
        assert_eq!((&s.mz, &own), (&shown.mz, &want), "{}: the sum", s.id);
        assert_eq!(y.iter().sum::<f64>(), want.iter().sum::<f64>());
        let (first, last) = if s.level == 1 {
            assert!(m.scan.is_none(), "a whole frame has no place on the ramp");
            (0.0, 917.0)
        } else {
            let a = 20.0 + ((k - 1) % 12) as f64 * 70.0;
            let (mid, unit) = m.scan.expect("the scan's own mobility");
            assert_eq!(unit, "k0");
            assert!((mid - k0(a + 15.0)).abs() < 1e-9, "{}", s.id);
            (a, a + 29.0)
        };
        let within = |x: f64| x <= k0(first) + 1e-6 && x >= k0(last) - 1e-6;
        assert!(v.iter().all(|&x| within(x)), "{}: range", s.id);
    }
    assert!(repeated > 0, "the frame has one m/z at several mobilities");
    assert!(!text.contains("inverse mobility 1/K0 of each point"));
}

#[test]
fn the_smallest_mzml_opens_with_the_same_peaks() {
    let mut l = open(pasef::folder_mobility(1, 4000, 1200, 2));
    let opz = mzlab_core::mzmlwrite::Options {
        numpress: true,
        ..Default::default()
    };
    let bytes = Vec::new();
    let bytes =
        mzlab_core::readers_mzml::write_with(&mut *l, 0, bytes, &mut |_, _| {}, opz).unwrap();
    let file = Member {
        name: "x.mzML".into(),
        dim: bytes.len() as u64,
        data: Box::new(bytes),
        sha1: None,
    };
    let set = FileSet {
        members: vec![file],
    };
    let mut again = mzlab_lettori::open(set, &Limits::desktop()).unwrap();
    for k in 0..l.index(0).unwrap().len() {
        let (a, b) = (l.scan(0, k).unwrap(), again.scan(0, k).unwrap());
        assert_eq!(a.mz.len(), b.mz.len(), "{}", a.id);
        for i in 0..a.mz.len() {
            assert!((a.mz[i] - b.mz[i]).abs() < 1e-5, "{}", a.id);
            let (x, y) = (a.intensity_f64(i), b.intensity_f64(i));
            assert!((x - y).abs() <= x * 1e-3, "{}: {x} {y}", a.id);
        }
    }
}

#[test]
fn a_run_without_a_usable_law_is_written_as_before_and_says_so() {
    // no table, and a law this program does not know
    for folder in [
        pasef::folder(1, 200, 100),
        pasef::folder_mobility(1, 200, 100, 7),
    ] {
        let mut l = open(folder);
        let (text, spectra) = written(&mut *l);
        for (k, (s, m)) in spectra.iter().enumerate() {
            assert!(m.is_none());
            assert_eq!(s.mz, l.scan(0, k).unwrap().mz);
        }
        assert!(text.contains("inverse mobility 1/K0 of each point"));
        assert!(l.method(0).unwrap().contains("meta.notDecoded"));
    }
    let known = open(pasef::folder_mobility(1, 200, 100, 2)).method(0);
    assert!(!known.unwrap().contains("meta.notDecoded"));
}

#[test]
fn a_negative_run_of_a_new_control_software_opens_whole() {
    let mut plus = open(pasef::folder_mobility(1, 4000, 1200, 2));
    let mut minus = open(pasef::folder_negative(1, 4000, 1200));
    let (_, a) = written(&mut *plus);
    let (text, b) = written(&mut *minus);
    assert_eq!((a.len(), b.len()), (121, 121));
    let ((lo, hi), [c0, c1, c2]) = pasef::MODEL_2;
    let mut inside = 0;
    for ((s, m), (t, w)) in a.iter().zip(&b) {
        assert_eq!(t.polarity, -1, "{}", t.id);
        // the same scans have the same 1/K0
        let of = |m: &Option<Mobility>| m.as_ref().and_then(|m| m.values.clone());
        assert!(of(m).is_some() && of(m) == of(w), "{}", t.id);
        for (x, y) in s.mz.iter().zip(&t.mz) {
            if (lo..hi).contains(x) {
                let want = x - (c0 + c1 * x + c2 * x * x);
                assert!((y - want).abs() < 1e-9, "{}: {y} {want}", t.id);
                inside += 1;
            }
        }
    }
    assert!(inside > 1000);
    assert!(text.contains("name=\"collision energy\" value=\"30\""));
    assert!(text.contains("@30\"") && !text.contains("@-30"));
}
