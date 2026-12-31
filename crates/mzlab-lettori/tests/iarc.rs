//! The reader of `.iarc` archives (docs/agenti/iarc.md) on archives made in the test: the samples and their traces, the results, cut copies, damaged parts and wrong names. Invented numbers only.
#![cfg(feature = "hdf5")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_iarc;

use common_iarc::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

fn open(name: &str, b: Vec<u8>) -> Result<Box<dyn Reader>, String> {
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

/// The run with `change` made to its files.
fn changed(change: impl FnOnce(&mut Files)) -> Result<Box<dyn Reader>, String> {
    let mut f = files();
    change(&mut f);
    open("run.iarc", pack(&f))
}

fn ids(l: &mut dyn Reader, c: usize) -> Vec<String> {
    let all = l.chromatograms(c).unwrap();
    all.into_iter().map(|x| x.id).collect()
}

fn names(l: &dyn Reader) -> Vec<&str> {
    l.samples().iter().map(|s| s.name.as_str()).collect()
}

fn method(l: &mut dyn Reader, c: usize) -> serde_json::Value {
    serde_json::from_str(&l.method(c).unwrap()).unwrap()
}

/// (value, unit) of the fields of a place with a name.
fn field(m: &serde_json::Value, place: &str, name: &str) -> Vec<(String, String)> {
    let all = m["fields"].as_array().unwrap().iter();
    let mine = all.filter(|f| f["origin"] == place && f["key"] == name);
    let word = |v: &serde_json::Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let unit = |f: &serde_json::Value| f["unit"].as_str().unwrap_or_default().to_string();
    mine.map(|f| (word(&f["value"]), unit(f))).collect()
}

fn one(v: &str, unit: &str) -> Vec<(String, String)> {
    vec![(v.into(), unit.into())]
}

fn warned(m: &serde_json::Value) -> String {
    m["warnings"].to_string()
}

const FIRST: [&str; 8] = [
    "SIM SIC Q1=28 name=N2",
    "SIM SIC Q1=29 name=N2",
    "SIM SIC Q1=30 name=N2",
    "SIM SIC transition=3 name=N2 Beam4",
    "SIM SIC Q1=44 name=CO2",
    "SIM SIC Q1=45 name=CO2",
    "SIM SIC Q1=46 name=CO2",
    "SIM SIC transition=7 name=CO2 Beam4",
];

/// The current of a collector in nA, as `tests/hdf5_fixtures.py` writes it.
fn current(base: f64, rows: usize, k: usize) -> f64 {
    let far = (k as f64 - rows as f64 / 2.0) / 3.0;
    base * (1.0 + (-(far * far)).exp())
}

#[test]
fn each_sample_has_a_trace_for_each_collector_with_its_mass_unit_and_time() {
    let mut l = open("day/run.IARC", run()).unwrap();
    assert_eq!(l.format().id(), "elementar-iarc");
    // in the order they were run, and a pause of the sequence is no sample
    assert_eq!(names(&*l), ["leaf α", "standard"]);
    assert_eq!(ids(&mut *l, 0), FIRST);
    assert_eq!(
        ids(&mut *l, 1),
        FIRST[4..]
            .iter()
            .map(|t| t.replace("=7", "=3"))
            .collect::<Vec<_>>()
    );
    assert!(l.index(0).unwrap().is_empty());
    let base = [[2.0, 0.015, 0.01, 1.0], [3.0, 0.035, 0.0125, 1.0]];
    for (n, id) in FIRST.iter().enumerate() {
        let (g, c) = (n / 4, n % 4);
        let t = l.chromatogram(0, id).unwrap();
        assert_eq!(t.unit, "nA");
        assert_eq!(t.time.len(), ROWS[g], "{id}");
        for k in 0..ROWS[g] {
            // the second gas starts 30 s after the first
            let minutes = (30 * g + k) as f64 / 60.0;
            assert!((t.time[k] - minutes).abs() < 1e-9, "{id} {k}");
            let y = current(base[g][c], ROWS[g], k);
            assert!((t.intensity[k] / y - 1.0).abs() < 1e-12, "{id} {k}");
        }
    }
    for c in 0..2 {
        assert_eq!(l.losses(c).unwrap().cause, "");
        let m = method(&mut *l, c);
        assert!(m["warnings"].as_array().is_none_or(Vec::is_empty), "{m}");
    }
    // the second starts at its own zero
    let t = l.chromatogram(1, FIRST[4]).unwrap();
    assert_eq!(t.time[0], 0.0);
}

#[test]
fn the_results_and_the_sequence_are_in_the_method_of_their_sample() {
    let mut l = open("run.iarc", run()).unwrap();
    let m = method(&mut *l, 0);
    assert_eq!(m["sample"]["name"], "leaf α");
    assert_eq!(m["origin"]["acquired"], "2024-03-01T10:10:00");
    // one identifier, a different value in each gas
    let row = "iarc:peak N2 1";
    assert_eq!(
        field(&m, row, "measured δ15N"),
        one("4.5", "per mil vs Air")
    );
    assert_eq!(field(&m, row, "area"), one("0.25", "A s"));
    let row = "iarc:peak CO2 1";
    assert_eq!(
        field(&m, row, "measured δ13C"),
        one("-21.5", "per mil vs VPDB")
    );
    let all = m["fields"].as_array().unwrap();
    // a value nobody names is left out
    assert!(all.iter().all(|f| f["value"] != "77" && f["value"] != 77));
    assert_eq!(
        field(&m, "iarc:elements", "Nitrogen amount"),
        one("12.5", "%")
    );
    assert_eq!(field(&m, "iarc:sequence", "Weight"), one("0.75", ""));
    assert_eq!(field(&m, "iarc:sequence", "Tray"), one("tray one", ""));
    assert_eq!(field(&m, "iarc:CO2", "H3 factor"), one("7.5", ""));
    assert!(field(&m, "iarc:N2", "H3 factor").is_empty());
    let m = method(&mut *l, 1);
    assert_eq!(m["sample"]["name"], "standard");
    assert!(field(&m, "iarc:peak CO2 1", "measured δ13C").is_empty());
}

#[test]
fn a_sample_reads_the_same_after_another() {
    let mut l = open("run.iarc", run()).unwrap();
    let first = mzml(&mut *l);
    l.chromatograms(1).unwrap();
    assert_eq!(mzml(&mut *l), first);
}

#[test]
fn a_missing_part_leaves_the_others_and_is_named() {
    // no points of one gas
    let mut l = changed(|f| f.retain(|x| x.0 != "5.hdf5")).unwrap();
    assert_eq!(ids(&mut *l, 0), FIRST[..4]);
    assert_eq!(l.losses(0).unwrap().cause, TRUNCATED);
    assert!(warned(&method(&mut *l, 0)).contains("5.hdf5: not in the file"));
    assert_eq!(l.losses(1).unwrap().cause, "");

    // points that do not read
    let mut l = changed(|f| f[1].1.truncate(700)).unwrap();
    assert_eq!(ids(&mut *l, 0), FIRST[..4]);
    assert!(warned(&method(&mut *l, 0)).contains("5.hdf5: "));

    // no processing list: every trace is there, named by its collector
    let mut l = changed(|f| f.retain(|x| !x.0.starts_with("Proc"))).unwrap();
    let all = ids(&mut *l, 0);
    assert_eq!(all.len(), 8);
    assert_eq!(all[0], "SIM SIC transition=0 name=N2 Beam1");
    assert!(warned(&method(&mut *l, 0)).contains("masses of the collectors for N2"));

    // a damaged document
    let mut l = changed(|f| f[4].1 = b"<SerialisedMethod><Seri".to_vec()).unwrap();
    assert_eq!(ids(&mut *l, 0), FIRST);
    assert!(warned(&method(&mut *l, 0)).contains("Method_3"));
}

#[test]
fn points_without_a_sample_open_against_the_scan() {
    let mut l = changed(|f| f.retain(|x| !x.0.starts_with("Task"))).unwrap();
    assert_eq!(names(&*l), ["4.hdf5", "5.hdf5", "9.hdf5"]);
    let all = ids(&mut *l, 1);
    assert_eq!(all.len(), 4);
    assert!(all[0].contains("CO2 m/z 44 against scan"), "{all:?}");
    let t = l.chromatogram(1, &all[0]).unwrap();
    assert_eq!(t.time[..3], [0.0, 1.0, 2.0]);
    assert_eq!(l.losses(1).unwrap().cause, TRUNCATED);
}

#[test]
fn a_cut_copy_opens_with_what_is_before_the_cut() {
    let b = run();
    let mut opened = 0;
    for cut in (1..b.len()).step_by(97) {
        match open("run.iarc", b[..cut].to_vec()) {
            Ok(mut l) => {
                opened += 1;
                for c in 0..l.samples().len() {
                    l.chromatograms(c).unwrap();
                    assert_eq!(l.losses(c).unwrap().cause, TRUNCATED, "{cut} {c}");
                    let w = warned(&method(&mut *l, c));
                    assert!(w.contains("the end of the file"), "{cut} {c}");
                }
            }
            Err(e) => assert!(
                e.starts_with("err.file.iarcDamaged") || cut < 4,
                "{cut}: {e}"
            ),
        }
    }
    // from the end of the first points on, every copy opens
    let points = 60 + N2.len();
    assert!(opened >= (b.len() - points) / 97, "{opened}");
}

#[test]
fn another_file_with_the_name_is_refused() {
    for b in [b"not an archive".to_vec(), Vec::new()] {
        assert!(open("run.iarc", b).is_err());
    }
    let other = |f: &mut Files| f.retain(|x| x.0 == "Info");
    let e = changed(other).map(|_| ()).unwrap_err();
    assert!(e.starts_with("err.file.iarcDamaged"), "{e}");
}
