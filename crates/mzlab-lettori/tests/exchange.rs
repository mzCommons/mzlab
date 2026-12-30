//! The readers of the small exchange formats, `.spc`, GAML, AnIML, `.mea` and mzDB, on files made in the test: what they read, what they refuse, cut files. Invented numbers only.
#![cfg(feature = "misc")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_exchange;
mod common_sqlite;

use common_exchange::*;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(name: &str, b: impl Into<Vec<u8>>) -> Result<Box<dyn Reader>, String> {
    let b = b.into();
    let fs = FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(fs, &Limits::sito()).map_err(|e| e.to_string())
}

fn read(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(0, k).unwrap();
    let pairs = s.mz.iter().zip(&s.intensity);
    pairs.map(|(m, y)| (*m, f64::from(*y))).collect()
}

fn trace(l: &mut dyn Reader, id: &str) -> (Vec<f64>, Vec<f64>) {
    let c = l.chromatogram(0, id).unwrap();
    (c.time, c.intensity)
}

fn ids(l: &mut dyn Reader) -> Vec<String> {
    let all = l.chromatograms(0).unwrap();
    all.iter().map(|c| c.id.clone()).collect()
}

/// What a file with traces alone says when it is cut: spectra missing, traces short and the cause.
fn cut(l: &mut dyn Reader) -> (usize, usize, &'static str) {
    let lost = l.losses(0).unwrap();
    assert!(lost.partial());
    (l.missing(0), lost.traces, lost.cause)
}

/// The spectra of the run every format writes.
fn is_the_run(l: &mut dyn Reader, format: &str) {
    assert_eq!(l.format().id(), format);
    let times: Vec<f64> = l.index(0).unwrap().iter().map(|e| e.rt).collect();
    let want: Vec<f64> = (0..SCANS).map(minute).collect();
    assert_eq!(times, want, "{format}");
    for k in 0..SCANS {
        assert_eq!(read(l, k), points(k), "{format} {k}");
    }
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read, lost.cause), (SCANS, SCANS, ""));
    let text = mzml(l);
    assert!(text.contains("Mix 1"), "{format}");
    assert!(text.contains("2020-01-02T03:04"), "{format}");
}

fn is_the_array(l: &mut dyn Reader) {
    let d = l.dad_data(0).unwrap().expect("a diode array");
    let (_, whole) = trace(l, "DAD TWC");
    assert_eq!(whole.len(), DAD_ROWS);
    for (k, total) in whole.iter().enumerate() {
        let sum: f64 = absorbance(k).iter().map(|a| a * 1000.0).sum();
        assert!((total - sum).abs() < 1e-6);
    }
    assert!(!mzlab_core::transport::encode_dad(&d).is_empty());
}

#[test]
fn an_spc_with_own_masses_is_a_run() {
    is_the_run(&mut *open("a.SPC", spc_run()).unwrap(), "grams-spc");
}

/// Zeros at the end take the masses of the last spectra too: more than one point at m/z 0 is damage. Counts of zero alone are values.
#[test]
fn an_spc_whose_end_is_blank_is_told_by_its_masses() {
    let whole = spc_run();
    let mut b = whole.clone();
    b[whole.len() / 2..].fill(0);
    assert!(open("run.spc", b).unwrap().losses(0).unwrap().lost() > 0);
    let mut b = whole.clone();
    b[whole.len() - 4..].fill(0);
    assert!(!open("run.spc", b).unwrap().losses(0).unwrap().partial());
}

#[test]
fn an_spc_over_wavelength_and_time_is_a_diode_array() {
    is_the_array(&mut *open("a.spc", spc_dad()).unwrap());
}

#[test]
fn an_spc_over_time_is_a_trace() {
    let mut l = open("a.spc", spc_trace()).unwrap();
    let want = vec![0.0, 0.5, 1.0, 1.5, 2.0];
    assert_eq!(
        trace(&mut *l, "Trace 1"),
        (want, vec![1.0, 2.0, 8.0, 3.0, 1.0])
    );
}

#[test]
fn the_first_form_of_spc_has_swapped_integers() {
    let mut l = open("a.spc", spc_old()).unwrap();
    let got: Vec<f64> = read(&mut *l, 0).iter().map(|p| p.1).collect();
    let want: Vec<f64> = OLD.to_vec();
    assert_eq!(got, want);
    assert!(mzml(&mut *l).contains("1995-01-02T03:04"));
}

#[test]
fn an_spc_of_another_technique_is_refused_by_its_axis() {
    let mut b = spc_trace();
    b[28] = 1;
    let e = open("a.spc", b).err().unwrap();
    assert!(
        e.contains("err.file.notMass") && e.contains("Wavenumber"),
        "{e}"
    );
    // other programs use the ending too
    let e = open("a.spc", *b"PK\x03\x04 something else").err().unwrap();
    assert!(e.contains("err.file.not"), "{e}");
}

#[test]
fn a_gaml_has_spectra_traces_and_a_diode_array() {
    let mut l = open("a.gaml", gaml()).unwrap();
    is_the_run(&mut *l, "gaml");
    is_the_array(&mut *l);
    // the trace linked to the spectra is their total, not another trace
    assert_eq!(trace(&mut *l, "Pump").1, [5.0, 6.0, 7.0, 6.0]);
    let all = ids(&mut *l);
    assert_eq!(all.iter().filter(|i| *i == "TIC").count(), 1, "{all:?}");
    assert_eq!(l.index(0).unwrap()[0].polarita, 1);
    let e = open("n.gaml", gaml_nmr()).err().unwrap();
    assert!(e.contains("err.file.notMass") && e.contains("NMR"), "{e}");
}

#[test]
fn the_spectra_of_an_animl_have_the_time_of_their_parent() {
    let mut l = open("a.animl", animl()).unwrap();
    is_the_run(&mut *l, "animl");
    assert_eq!(trace(&mut *l, "UV 254").1, [1.0, 4.0, 2.0, 1.0]);
    let e = l.index(0).unwrap();
    let last = &e[SCANS - 1];
    assert_eq!((last.livello, last.precursore), (2, Some(ION)));
    assert!(e.iter().all(|e| e.polarita == 1));
}

#[test]
fn a_mea_is_traces_over_the_retention_time() {
    let mut l = open("a.mea", mea()).unwrap();
    assert!(l.index(0).unwrap().is_empty());
    let (time, sum) = trace(&mut *l, "Sum over the drift time");
    assert!(time
        .iter()
        .enumerate()
        .all(|(k, t)| (t - k as f64 * 0.05).abs() < 1e-12));
    assert_eq!(sum, [109.0, 110.0, 190.0, 110.0, 110.0]);
    let top = trace(&mut *l, "Highest point of the drift time").1;
    assert_eq!(top, [100.0, 90.0, 120.0, 90.0, 100.0]);
    let ions = trace(&mut *l, "Reactant ion peak").1;
    assert_eq!(ions, [100.0, 90.0, 60.0, 90.0, 100.0]);
    assert_eq!(trace(&mut *l, "Flow Epc 1").1, [10.0, 20.0, 30.0]);
    assert_eq!(trace(&mut *l, "Pressure Ambient").1, [101.0, 102.0]);
}

#[test]
fn a_raw_of_totalchrom_is_the_trace_of_its_detector() {
    for name in ["S 1.raw", "S 1.RAW", "S 1.penx"] {
        let mut l = open(name, totalchrom()).unwrap();
        assert_eq!(l.format().id(), "totalchrom");
        assert!(l.index(0).unwrap().is_empty());
        assert_eq!(ids(&mut *l), ["Detector A"]);
        let (time, y) = trace(&mut *l, "Detector A");
        assert_eq!(y, FID.map(f64::from));
        let near = |(k, t): (usize, &f64)| (t - k as f64 / 1500.0).abs() < 1e-15;
        assert!(time.iter().enumerate().all(near), "{time:?}");
        let text = mzml(&mut *l);
        assert!(text.contains("startTimeStamp=\"2020-01-02T03:04:05"));
        for told in ["GC 500", "Mix 1 by FID", "Column 30 m"] {
            assert!(text.contains(told), "{told}");
        }
        assert!(text.contains("MS:1000824") && !text.contains("Thermo"));
        // the ending the page gives is not the name of the file
        assert!(!text.contains(".penx"));
        assert_eq!(l.losses(0).unwrap().cause, "");
    }
}

#[test]
fn a_cut_raw_of_totalchrom_keeps_its_points() {
    let whole = totalchrom();
    let points: Vec<u8> = FID.iter().flat_map(|v| v.to_be_bytes()).collect();
    let start = whole.windows(points.len()).position(|w| w == points);
    let start = start.unwrap();
    let mut l = open("a.raw", &whole[..start + 14]).unwrap();
    assert_eq!(trace(&mut *l, "Detector A").1, [1000.0, 1010.0, 5000.0]);
    assert_eq!(cut(&mut *l), (0, 1, TRUNCATED));
    // the method alone is missing: every point is there
    let mut l = open("a.raw", &whole[..start + points.len() + 9]).unwrap();
    assert_eq!(trace(&mut *l, "Detector A").1.len(), FID.len());
    assert_eq!(l.losses(0).unwrap(), Losses::complete(0));
    for n in [4, 90, start, start + 3] {
        let e = open("a.raw", &whole[..n]).err().unwrap();
        assert!(e.contains("a.raw"), "{n}: {e}");
    }
    // zeros in the place of the end, which a stopped download can leave, are no signal
    let blank = |n: usize| [&whole[..n], &vec![0; whole.len() - n]].concat();
    let mut l = open("a.raw", blank(start + 8)).unwrap();
    assert_eq!(trace(&mut *l, "Detector A").1, [1000.0, 1010.0]);
    assert_eq!(cut(&mut *l), (0, 1, TRUNCATED));
    let e = open("a.raw", blank(start)).err().unwrap();
    assert!(e.contains("a.raw"), "{e}");
}

#[test]
fn a_mzdb_joins_the_slices_of_each_spectrum() {
    let mut l = open("a.mzDB", mzdb()).unwrap();
    is_the_run(&mut *l, "mzdb");
    let e = l.index(0).unwrap();
    let last = &e[SCANS - 1];
    assert_eq!((last.livello, last.precursore), (2, Some(ION)));
    assert_eq!(e[0].polarita, 1);
    // the term of the analyzer has its name of today: with the one of the file the conversion was refused
    let name = "name=\"fourier transform ion cyclotron resonance\"";
    assert!(mzml(&mut *l).contains(name));
}

/// A block can be gone from a database that is sound in every other way (#9822).
#[test]
fn a_mzdb_without_a_block_is_told() {
    for (without, short) in [(1, 2), (3, 1), (4, 1)] {
        let mut l = open("a.mzDB", mzdb_with(Some(without), None)).unwrap();
        // found as the spectra are read, and counted once however often they are
        for k in (0..SCANS).chain(0..SCANS) {
            assert!(l.scan(0, k).is_ok(), "{without} {k}");
        }
        let losses = l.losses(0).unwrap();
        assert_eq!(
            (losses.declared, losses.lost()),
            (SCANS, short),
            "{without}"
        );
        assert!(losses.partial(), "{without}");
    }
}

/// A spectrum that names no encoding is counted, and those that share its blocks keep what can be found (#9823).
#[test]
fn a_mzdb_with_an_unknown_encoding_is_told() {
    // the second spectrum of a block: only it is lost. The first: the one after it cannot be found either
    for (unencoded, lost) in [(1, 1), (0, 2), (2, 1), (SCANS - 1, 1)] {
        let mut l = open("a.mzDB", mzdb_with(None, Some(unencoded))).unwrap();
        let losses = l.losses(0).unwrap();
        assert_eq!(
            (losses.declared, losses.lost()),
            (SCANS, lost),
            "{unencoded}"
        );
        assert_eq!(l.index(0).unwrap().len(), SCANS - 1, "{unencoded}");
        for k in 0..SCANS - 1 {
            assert!(l.scan(0, k).is_ok(), "{unencoded} {k}");
        }
    }
}

/// The end of the file holds the first blocks of points: with zeros there the spectra are short of points, and said to be.
#[test]
fn a_mzdb_with_an_empty_end_is_told() {
    for n in [16, 40, 64] {
        let mut b = mzdb();
        let from = b.len() - n;
        b[from..].fill(0);
        let mut l = open("a.mzDB", b).unwrap();
        let failed = (0..SCANS).any(|k| l.scan(0, k).is_err());
        assert!(failed || l.losses(0).unwrap().partial(), "{n}");
    }
}

/// A file cut at any length gives an error with a key, or what comes before the cut with the loss said.
#[test]
fn a_cut_file_says_so() {
    for (name, whole) in [
        ("a.spc", spc_run()),
        ("d.spc", spc_dad()),
        ("a.gaml", gaml()),
        ("a.animl", animl()),
        ("a.mea", mea()),
        ("a.mzdb", mzdb()),
    ] {
        let mut kept = 0;
        for n in (0..whole.len() - 40).step_by(11) {
            match open(name, &whole[..n]) {
                Err(e) => assert!(e.contains("err."), "{name} {n}: {e}"),
                Ok(mut l) => {
                    kept += 1;
                    let n_scans = l.index(0).unwrap().len();
                    for k in 0..n_scans {
                        assert!(read(&mut *l, k).len() <= points(k).len(), "{name} {n}");
                    }
                    assert!(l.losses(0).unwrap().partial(), "{name} {n}: a silent loss");
                }
            }
        }
        assert!(kept > 0, "{name}");
    }
}

#[test]
fn missing_scan_times_are_distinct_from_zero_in_both_writers() {
    use mzlab_core::{mzmlwrite::Options, readers_mzml::write_with};
    let source = String::from_utf8(animl()).unwrap();
    let mut full = open("full.animl", animl()).unwrap();
    let originals = ["TIC", "BPC"].map(|id| (id, trace(&mut *full, id).1));
    let uv = trace(&mut *full, "UV 254");
    for mask in 0..1 << SCANS {
        let mut xml = source.clone();
        let mut expected = Vec::new();
        for k in 0..SCANS {
            let t = minute(k);
            let value = if k == 0 { 0.0 } else { t };
            let present = mask & (1 << k) != 0;
            let replacement = if present {
                format!("<StartValue><D>{value}</D></StartValue>")
            } else {
                String::new()
            };
            xml = xml.replace(
                &format!("<StartValue><D>{t}</D></StartValue>"),
                &replacement,
            );
            expected.push(present.then_some(value));
        }
        let mut l = open("mixed.animl", xml.into_bytes()).unwrap();
        assert_eq!(l.losses(0).unwrap().no_times, mask == 0);
        for thread in [1, 4] {
            let opt = Options {
                thread,
                ..Options::default()
            };
            let bytes = write_with(&mut *l, 0, Vec::new(), &mut |_, _| {}, opt).unwrap();
            let text = String::from_utf8(bytes).unwrap();
            let times: Vec<Option<f64>> = text
                .split("<spectrum ")
                .skip(1)
                .map(|s| {
                    let spectrum = s.split_once("</spectrum>").unwrap().0;
                    spectrum
                        .split_once("name=\"scan start time\" value=\"")
                        .map(|(_, tail)| tail.split_once('"').unwrap().0.parse().unwrap())
                })
                .collect();
            assert_eq!(times, expected, "mask {mask}, threads {thread}");
        }
        assert_eq!(trace(&mut *l, "UV 254"), uv);
        for (id, values) in &originals {
            if mask == 0 {
                assert!(!ids(&mut *l).iter().any(|name| name == id));
            } else {
                let points = expected
                    .iter()
                    .zip(values)
                    .filter_map(|(t, y)| t.map(|x| (x, *y)));
                assert_eq!(trace(&mut *l, id), points.unzip());
            }
        }
    }
}
