//! A timsTOF frame that fragments everything (broadband or in-source CID): its `FrameMsMsInfo` row isolates nothing (width 0, a placeholder mass). The
//! spectrum takes the scan range as its window and selects no ion, as a BAF run does; a negative or missing width is damaged metadata (synthetic folder).
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_sqlite;
use common_sqlite::{db_rows, pasef::block, V};

/// Two frames of scan mode `mode`, each with a `FrameMsMsInfo` row of this isolation width.
fn open(mode: i64, width: Option<f64>) -> Box<dyn Reader> {
    let one = block(&[vec![(1000, 5)], vec![(2000, 7)], vec![]]);
    let mut bin = one.clone();
    bin.extend(&one);
    let frame = |id: i64, pos: usize| {
        vec![
            V::N,
            V::R(0.1 * id as f64),
            V::T("+"),
            V::I(mode),
            V::I(2),
            V::I(pos as i64),
            V::I(12),
            V::I(7),
            V::I(3),
            V::I(2),
            V::I(1),
            V::R(25.0),
            V::R(30.0),
            V::R(100.0),
        ]
    };
    let info = |id: i64| {
        vec![
            V::I(id),
            V::N,
            V::R(50.0),
            width.map_or(V::N, V::R),
            V::N,
            V::R(70.0),
        ]
    };
    let meta = [
        ("TimsCompressionType", "2"),
        ("MzAcqRangeLower", "100"),
        ("MzAcqRangeUpper", "1000"),
    ];
    let mut cal = vec![V::N, V::I(1), V::R(0.125), V::R(18502.75), V::R(280.5)];
    cal.extend([V::R(150581.5), V::R(0.0), V::R(0.0), V::R(0.0), V::R(25.0)]);
    cal.extend([V::R(30.0), V::R(0.0), V::R(0.0)]);
    let tables = [
        ("GlobalMetadata", "CREATE TABLE GlobalMetadata (Key TEXT, Value TEXT)", meta.iter().map(|(k, v)| vec![V::T(k), V::T(v)]).collect()),
        ("Frames", "CREATE TABLE Frames (Id INTEGER PRIMARY KEY, Time REAL, Polarity TEXT, ScanMode INTEGER, MsMsType INTEGER, TimsId INTEGER, SummedIntensities INTEGER, MaxIntensity INTEGER, NumScans INTEGER, NumPeaks INTEGER, MzCalibration INTEGER, T1 REAL, T2 REAL, AccumulationTime REAL)", vec![frame(1, 0), frame(2, one.len())]),
        ("MzCalibration", "CREATE TABLE MzCalibration (Id INTEGER PRIMARY KEY, ModelType INTEGER, DigitizerTimebase REAL, DigitizerDelay REAL, C0 REAL, C1 REAL, C2 REAL, C3 REAL, C4 REAL, T1 REAL, T2 REAL, dC1 REAL, dC2 REAL)", vec![cal]),
        ("FrameMsMsInfo", "CREATE TABLE FrameMsMsInfo (Frame INTEGER, Parent INTEGER, TriggerMass REAL, IsolationWidth REAL, PrecursorCharge INTEGER, CollisionEnergy REAL)", vec![info(1), info(2)]),
    ];
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = vec![
        m("analysis.tdf", db_rows(&tables)),
        m("analysis.tdf_bin", bin),
    ];
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
}

fn written(l: &mut dyn Reader) -> String {
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut out, &mut |_, _| {}).unwrap();
    String::from_utf8(out).unwrap()
}

fn cv<'a>(x: &'a str, acc: &str) -> Option<&'a str> {
    let rest = &x[x.find(&format!("accession=\"{acc}\""))?..];
    let v = &rest[rest.find("value=\"")? + 7..];
    v.split('"').next()
}

#[test]
fn a_frame_that_isolates_nothing_has_the_scan_range_and_no_ion() {
    for (mode, name) in [(4, "bbCID"), (3, "isCID")] {
        let mut l = open(mode, Some(0.0));
        let row = &l.index(0).unwrap()[0];
        assert_eq!((row.livello, row.precursore), (2, Some(550.0)));
        assert_eq!(row.filtro, format!("TOF {name} MS2 @70"));
        let x = written(&mut *l);
        assert_eq!(cv(&x, "MS:1000827"), Some("550"), "window centre");
        assert_eq!(cv(&x, "MS:1000828"), Some("450"));
        assert_eq!(cv(&x, "MS:1000829"), Some("450"));
        assert_eq!(cv(&x, "MS:1000045"), Some("70"), "collision energy");
        assert_eq!(cv(&x, "MS:1000744"), None, "no ion was selected");
    }
}

#[test]
fn a_frame_with_a_window_keeps_its_ion() {
    let mut l = open(2, Some(4.0));
    assert_eq!(l.index(0).unwrap()[0].precursore, Some(50.0));
    let x = written(&mut *l);
    assert_eq!(cv(&x, "MS:1000744"), Some("50"));
    assert_eq!(cv(&x, "MS:1000828"), Some("2"));
}

#[test]
fn a_damaged_or_missing_width_keeps_the_ion_and_writes_no_offsets() {
    for width in [Some(-1.0), None] {
        let mut l = open(4, width);
        assert_eq!(l.index(0).unwrap()[0].precursore, Some(50.0));
        let x = written(&mut *l);
        assert_eq!(cv(&x, "MS:1000744"), Some("50"));
        assert_eq!(cv(&x, "MS:1000827"), Some("50"));
        assert_eq!(cv(&x, "MS:1000828"), None);
        assert_eq!(cv(&x, "MS:1000829"), None);
        let doc = l.method(0).unwrap();
        assert!(doc.contains("meta.damaged") && doc.contains("isolation bounds of 2 spectra"));
    }
}
