//! Electron-ionisation records have no precursor: they are read with precursor 0, built into a `.mzlib` and read back, and never match a precursor window.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::read::Library;

const MASSBANK_EI: &str = "ACCESSION: MSBNK-Test-EI000001\nRECORD_TITLE: Toluene; EI-B; MS\nCH$NAME: Toluene\n\
CH$LINK: INCHIKEY YXFVVABEGXRONW-UHFFFAOYSA-N\nAC$MASS_SPECTROMETRY: MS_TYPE MS\nAC$MASS_SPECTROMETRY: IONIZATION EI\n\
AC$MASS_SPECTROMETRY: ION_MODE POSITIVE\nAC$CHROMATOGRAPHY: KOVATS_RI 760\nLICENSE: CC BY\n\
PK$PEAK: m/z int. rel.int.\n  65 30 90\n  91 330 999\n  92 210 640\n//\n";
const MSP_GC: &str = "Name: Benzene\nRetentionIndex: 650\nNum Peaks: 3\n51 20\n77 150\n78 999\n";
const MSP_LC: &str = "Name: Caffeine\nPrecursorMZ: 195.0877\nPrecursor_type: [M+H]+\nIon_mode: P\nNum Peaks: 2\n138 100\n110 50\n";
const MSP_NOTHING: &str = "Name: Lost\nNum Peaks: 2\n51 20\n77 150\n";

#[test]
fn ei_records_without_precursor_are_read_with_precursor_zero() {
    let (set, stats) = parse_all(Format::MassBank, MASSBANK_EI.as_bytes());
    assert_eq!((set.len(), stats.no_prec), (1, 0));
    assert_eq!(set[0].prec, 0.0);
    assert!(set[0].ei);
    assert_eq!(set[0].ri, Some(760.0));
    assert_eq!(set[0].pol, 1);
    let (set, stats) = parse_all(Format::Msp, MSP_GC.as_bytes());
    assert_eq!((set.len(), stats.no_prec), (1, 0));
    assert_eq!((set[0].prec, set[0].ei), (0.0, true));
}

#[test]
fn a_record_with_neither_precursor_nor_ei_is_still_dropped() {
    let (set, stats) = parse_all(Format::Msp, MSP_NOTHING.as_bytes());
    assert_eq!((set.len(), stats.no_prec, stats.dropped), (0, 1, 1));
}

#[test]
fn ei_and_lc_records_share_one_library() {
    let text = format!("{MSP_GC}\n{MSP_LC}\n");
    let (set, _) = parse_all(Format::Msp, text.as_bytes());
    assert_eq!(set.len(), 2);
    let (bytes, info) = build_in_memory(&set, BuildOpts::default()).unwrap();
    assert_eq!(info.n_spectra, 2);
    let lib = Library::open(bytes, 1 << 20).unwrap();
    lib.verify().unwrap();
    let mut precs: Vec<f64> = (0..lib.n_spectra())
        .map(|i| lib.rec(i).unwrap().prec)
        .collect();
    precs.sort_by(f64::total_cmp);
    assert_eq!(precs.len(), 2);
    assert_eq!(precs[0], 0.0);
    assert!((precs[1] - 195.0877).abs() < 1e-4);
}

#[test]
fn an_ei_library_is_detected_as_gc_ei_and_keeps_its_retention_index() {
    let (set, _) = parse_all(Format::MassBank, MASSBANK_EI.as_bytes());
    let (bytes, _) = build_in_memory(&set, BuildOpts::default()).unwrap();
    let lib = Library::open(bytes, 1 << 20).unwrap();
    lib.verify().unwrap();
    assert_eq!(lib.n_spectra(), 1);
    assert_eq!(lib.rec(0).unwrap().ri_val(), Some(760.0));
    assert_eq!(lib.info().tech, Some(mzlab_lib::libinfo::Tech::GcEi));
}

#[test]
fn precursor_searches_never_return_an_ei_entry() {
    use mzlab_lib::search::{analogs, identity, AnalogOpts, IdentityOpts, Query, Tol};
    use mzlab_lib::spec::{Meta, Spectrum};
    let mz = [60.0, 80.5, 120.25, 150.0];
    let it = [10.0, 30.0, 100.0, 50.0];
    let mk = |prec: f64, ei: bool, name: &str| Spectrum {
        prec,
        pol: 1,
        mz: mz.to_vec(),
        it: it.to_vec(),
        meta: Meta {
            name: name.into(),
            ..Default::default()
        },
        rt: None,
        ri: ei.then_some(900.0),
        ei,
        isolation: None,
    };
    let set = vec![mk(0.0, true, "ei"), mk(300.0, false, "lc")];
    let (b, _) = build_in_memory(&set, BuildOpts::default()).unwrap();
    let lib = Library::open(&b[..], 1 << 20).unwrap();
    let q = Query::new(300.0, 1, &mz, &it).unwrap();
    let o = IdentityOpts {
        prec_tol: Tol::Da(500.0),
        frag_da: 0.01,
        pol: 1,
        top: 10,
    };
    let names: Vec<String> = identity(&lib, &q, &o)
        .unwrap()
        .iter()
        .map(|h| lib.meta(h.index).unwrap().name)
        .collect();
    assert_eq!(
        names,
        ["lc"],
        "even a window wider than the precursor must not pull in the entry that has none"
    );
    let a = AnalogOpts::default();
    let hits = analogs(&lib, &q, &a).unwrap();
    assert!(hits.iter().all(|h| lib.meta(h.index).unwrap().name != "ei"));
}

#[test]
fn ei_ranges_give_exactly_the_entries_with_no_precursor() {
    let text = format!("{MSP_LC}\n{MSP_GC}\n{MSP_GC}\n");
    let (set, _) = parse_all(Format::Msp, text.as_bytes());
    let (bytes, _) = build_in_memory(&set, BuildOpts::default()).unwrap();
    let lib = Library::open(bytes, 1 << 20).unwrap();
    let n: u32 = lib
        .ei_ranges(0)
        .unwrap()
        .iter()
        .map(|r| r.end - r.start)
        .sum();
    assert_eq!(n, 2);
    let n_lc: u32 = lib
        .ranges(0, f64::NEG_INFINITY, f64::INFINITY)
        .unwrap()
        .iter()
        .map(|r| r.end - r.start)
        .sum();
    assert_eq!(n_lc, 1);
}

/// MassBank writes `KOVATS_RTI` or `RETENTION_INDEX` (`KOVATS_RI` is in none of its records). An index of a polar column is on another scale.
#[test]
fn massbank_states_its_retention_index_in_two_tags() {
    let ri = |lines: &str| {
        let text = MASSBANK_EI.replace("AC$CHROMATOGRAPHY: KOVATS_RI 760\n", lines);
        let (set, _) = parse_all(Format::MassBank, text.as_bytes());
        assert_eq!((set.len(), set[0].ei), (1, true), "{lines}");
        set[0].ri
    };
    assert_eq!(ri("AC$CHROMATOGRAPHY: KOVATS_RTI 762.5\n"), Some(762.5));
    assert_eq!(ri("AC$CHROMATOGRAPHY: RETENTION_INDEX 764\n"), Some(764.0));
    assert_eq!(ri("AC$CHROMATOGRAPHY: RETENTION_INDEX NA\n"), None);
    assert_eq!(ri(""), None);
    let on = |column: &str| {
        ri(&format!(
            "AC$CHROMATOGRAPHY: RETENTION_INDEX 764\nAC$CHROMATOGRAPHY: COLUMN_NAME {column}\n"
        ))
    };
    for column in [
        "DB-5MS",
        "CP-SIL 8 CB LOW BLEED/MS",
        "Rtx-1",
        "InertCap 5MS/NP 0.25 mmI.D. x 50 m, df=0.25 um",
        "in-house",
    ] {
        assert_eq!(on(column), Some(764.0), "{column}");
    }
    for column in [
        "DB-17MS",
        "Rtx-1701",
        "HP-INNOWax",
        "ZB-WAXplus 30 m",
        "DB-FFAP",
        "HP-88",
    ] {
        assert_eq!(on(column), None, "{column}");
    }
}

/// `RETENTIONTIME: -1` is a compound that was never timed: the index next to it is an estimate (the MS-DIAL kit). The record is still an EI one.
#[test]
fn an_index_of_a_compound_that_was_never_timed_is_not_read() {
    let read = |time: &str| {
        let text = format!("NAME: x\n{time}RETENTIONINDEX: 1512.25\nIONMODE: Positive\nNum Peaks: 2\n51 20\n77 150\n\n");
        let (set, stats) = parse_all(Format::Msp, text.as_bytes());
        assert_eq!((set.len(), stats.dropped), (1, 0), "{time}");
        assert_eq!((set[0].prec, set[0].ei), (0.0, true), "{time}");
        set[0].ri
    };
    assert_eq!(read("RETENTIONTIME: -1\n"), None);
    assert_eq!(read("RETENTIONTIME: 8.4\n"), Some(1512.25));
    assert_eq!(read(""), Some(1512.25));
}
