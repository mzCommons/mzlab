//! EI libraries as the GC-MS programs export them (NIST MSP, AMDIS `.msl`), with no ionisation field: read as EI, while an MS/MS record that lost its
//! precursor stays out. Every compound, number and value here is invented.
use mzlab_lib::parse::{detect, parse_all, Format};

const NIST: &str = "Name: Testane\nFormula: C7H8\nMW: 92\nCAS#: 0000-00-0;  NIST#: 1\nDB#: 1\nComments: invented\nNum Peaks: 4\n\
39 90; 65 110; 91 999; 92 600;\n";
const NIST_RI: &str = "Name: Testanol\nFormula: C7H8O\nMW: 108\nNIST#: 2\nRetention_index: StdPolar=1870/5/9 StdNP=1010/4/7 SemiStdNP=1036/2/30\n\
Num Peaks: 3\n77 500\n79 999\n108 700\n";
const MSL: &str = "NAME: Testone\nCASNO: 0000-00-0\nFORM: C8H8O\nRI: 0.0\nRT: 0.000\nNUM PEAKS: 5\n( 43 200) ( 51 300) ( 77 850)\n( 105 1000) ( 120 280)\n\n\
NAME: Testene\nCASNO: 0000-00-1\nRI: 890.0\nNUM PEAKS: 2\n(78 400)(104 1000)\n";

#[test]
fn a_nist_msp_record_without_an_ionisation_field_is_read_as_ei() {
    let (set, stats) = parse_all(Format::Msp, NIST.as_bytes());
    assert_eq!((set.len(), stats.no_prec), (1, 0));
    assert_eq!((set[0].prec, set[0].ei, set[0].ri), (0.0, true, None));
    assert_eq!(set[0].mz, [39.0, 65.0, 91.0, 92.0]);
}

#[test]
fn the_retention_index_is_the_one_of_the_non_polar_columns() {
    let ri = |text: &str| parse_all(Format::Msp, text.as_bytes()).0[0].ri;
    assert_eq!(ri(NIST_RI), Some(1036.0));
    assert_eq!(
        ri(&NIST_RI.replace(" SemiStdNP=1036/2/30", "")),
        Some(1010.0)
    );
    // a polar column only: the record is kept, without an index that cannot be compared
    let polar = NIST_RI.replace(" StdNP=1010/4/7 SemiStdNP=1036/2/30", "");
    assert_eq!(ri(&polar), None);
}

#[test]
fn an_amdis_msl_library_is_read_with_all_the_pairs_of_a_line() {
    assert_eq!(detect("mine.MSL", b"").unwrap(), Format::Msp);
    let (set, stats) = parse_all(Format::Msp, MSL.as_bytes());
    assert_eq!((set.len(), stats.dropped), (2, 0));
    assert_eq!(set[0].mz, [43.0, 51.0, 77.0, 105.0, 120.0]);
    assert_eq!(set[0].it, [200.0, 300.0, 850.0, 1000.0, 280.0]);
    assert_eq!((set[0].meta.formula.as_str(), set[0].ri), ("C8H8O", None));
    assert_eq!((set[1].mz.len(), set[1].ri), (2, Some(890.0)));
    assert!(set.iter().all(|s| s.ei && s.prec == 0.0));
}

#[test]
fn an_msms_record_that_lost_its_precursor_is_not_read_as_ei() {
    for line in [
        "Precursor_type: [M+H]+",
        "PrecursorMZ: 0",
        "Collision_energy: 20",
        "Spectrum_type: MS2",
        "Ionization: ESI",
        "Instrument_type: LC-ESI-QTOF",
        "Ion_mode: N",
        "Charge: 1",
    ] {
        let text = NIST.replace("DB#: 1", line);
        let (set, stats) = parse_all(Format::Msp, text.as_bytes());
        assert_eq!((set.len(), stats.no_prec), (0, 1), "{line}");
    }
    let named = NIST.replace("Name: Testane", "Name: Testane [M+H]+");
    assert!(parse_all(Format::Msp, named.as_bytes()).0.is_empty());
}

#[test]
fn the_rule_is_for_the_msp_family_only() {
    let mgf = "BEGIN IONS\nTITLE=x\nMW=92\n91 999\n92 600\nEND IONS\n";
    let (set, stats) = parse_all(Format::Mgf, mgf.as_bytes());
    assert_eq!((set.len(), stats.no_prec), (0, 1));
}

#[test]
fn msp_peak_lines_with_a_bracket_in_the_annotation_are_unchanged() {
    let text = "Name: A\nPrecursorMZ: 200.1\nNum Peaks: 2\n100.1 50 \"C6 (iso 13)\"\n120.2 999 \"(M-80)\"\n";
    let (set, _) = parse_all(Format::Msp, text.as_bytes());
    assert_eq!(
        (set[0].mz.as_slice(), set[0].it.as_slice()),
        (&[100.1, 120.2][..], &[50.0, 999.0][..])
    );
}

#[test]
fn an_index_of_a_polar_column_alone_says_the_record_is_gc() {
    let text = "Name: Testin\nRetention_index: StdPolar=1870.5\nNum Peaks: 2\n77 500\n79 999\n";
    for text in [
        text.to_string(),
        text.replace("StdPolar=1870.5", "1870\nColumn_name: DB-WAX"),
    ] {
        let (set, stats) = parse_all(Format::Msp, text.as_bytes());
        assert_eq!((set.len(), stats.no_prec), (1, 0), "{text}");
        assert_eq!((set[0].prec, set[0].ei, set[0].ri), (0.0, true, None));
    }
    // zero is «not measured»
    let none = text.replace("StdPolar=1870.5", "0.0");
    assert_eq!(parse_all(Format::Msp, none.as_bytes()).1.no_prec, 1);
}

#[test]
fn the_ionisation_stated_in_the_comments_is_read() {
    let record = |comment: &str, extra: &str| {
        format!("Name: Testate\nSpectrum_type: MS1\nIon_mode: N\n{extra}Comments: \"date=1\" \"ionization={comment}\" \"x=2\"\nNum Peaks: 2\n77 500\n79 999\n")
    };
    for said in ["Electron Impact (EI)", "EI", "electron ionization"] {
        for extra in ["", "PrecursorMZ: 227\n"] {
            let (set, _) = parse_all(Format::Msp, record(said, extra).as_bytes());
            assert_eq!(set.len(), 1, "{said} {extra}");
            assert_eq!((set[0].prec, set[0].ei), (0.0, true), "{said} {extra}");
        }
    }
    for said in ["ESI", "APCI", "electron capture"] {
        let (set, stats) = parse_all(Format::Msp, record(said, "").as_bytes());
        assert_eq!((set.len(), stats.no_prec), (0, 1), "{said}");
    }
    // a product-ion spectrum keeps its precursor, and an ionisation field wins over the comments
    for extra in ["Spectrum_type: MS2\n", "Ionization: APCI\n"] {
        let text = record("EI", "PrecursorMZ: 227\n").replace("Spectrum_type: MS1\n", extra);
        let (set, _) = parse_all(Format::Msp, text.as_bytes());
        assert_eq!(set[0].prec, 227.0, "{extra}");
    }
}
