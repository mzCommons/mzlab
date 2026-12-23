//! An original record comes back from a package with its peaks, metadata, licence, credits and source identifier (#6251). Every record is invented.
#[allow(dead_code)]
#[path = "../examples/round_trip.rs"]
mod example;

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::Spectrum;
use serde_json::{json, Value};
use std::io::Cursor;

const MASSBANK: &str = "ACCESSION: MSBNK-Invented-1
RECORD_TITLE: Fictacin A; LC-ESI-QTOF; MS2
AUTHORS: Rossi A, Bianchi B
LICENSE: CC BY
COPYRIGHT: Copyright (C) 2020 Invented Institute
PUBLICATION: Rossi A. Predicted and measured spectra. J. Invent. 1, 1 (2020). doi:10.0000/x.1
CH$NAME: Fictacin A
CH$NAME: Another name of it
CH$FORMULA: C8H10N4O2
CH$SMILES: Cn1cnc2c1c(=O)n(C)c(=O)n2C
CH$IUPAC: InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3
AC$INSTRUMENT_TYPE: LC-ESI-QTOF
AC$MASS_SPECTROMETRY: MS_TYPE MS2
AC$MASS_SPECTROMETRY: ION_MODE POSITIVE
AC$MASS_SPECTROMETRY: COLLISION_ENERGY 20 eV
MS$FOCUSED_ION: PRECURSOR_M/Z 301.12345
MS$FOCUSED_ION: ION_TYPE [M+H]+
PK$ANNOTATION: m/z num type
  80.05 1 b
PK$NUM_PEAK: 3
PK$PEAK: m/z int. rel.int.
  80.05123 30 300
  120.10001 100 999
  150.2 50 500
//
ACCESSION: MSBNK-Invented-2
RECORD_TITLE: Fictacin B; LC-ESI-QTOF; MS2
AUTHORS: Rossi A
LICENSE: CC0
COPYRIGHT: Invented Institute
PUBLICATION: NA
CH$NAME: Fictacin B
MS$FOCUSED_ION: PRECURSOR_M/Z 300
MS$FOCUSED_ION: PRECURSOR_TYPE [M+H]+
MS$FOCUSED_ION: ION_TYPE [M+Na]+
PK$NUM_PEAK: 4
PK$PEAK: m/z int. rel.int.
  70.1 100 999
  90.1 0.5 5
  110.1 50 500
  299.9 800 900
//
";

/// The same number in two files, as MSnLib has it.
fn msnlib(file: &str, name: &str, mz: &str) -> String {
    format!(
        "BEGIN IONS\nSPECTRUMID=1\nNAME={name}\nADDUCT=[M+H]+\nPEPMASS={mz}\nCHARGE=1\nIONMODE=POSITIVE\nCOLLISION_ENERGY=[20.0,40.0]\n\
         SOURCE_INSTRUMENT=Orbitrap\nPI=Anna Rossi\nDATACOLLECTOR=Bruno Bianchi\nUSI=mzspec:MSV000000000:{file}:1\nLICENSE=CC-BY-4.0\nNum peaks=2\n\
         55.05 10\n77.04 100\nEND IONS\n"
    )
}

fn library(spectra: &[Spectrum]) -> Library<Vec<u8>> {
    let bytes = build_in_memory(spectra, BuildOpts::default()).unwrap().0;
    Library::open(bytes, CACHE_BYTES).unwrap()
}

fn compare(fmt: Format, text: &str) -> (Library<Vec<u8>>, Value) {
    let lib = library(&parse_all(fmt, text.as_bytes()).0);
    let source = ("records".to_string(), 500, Cursor::new(text));
    let r = example::round_trip(&lib, vec![source]).unwrap();
    (lib, r)
}

/// Every field compared came back as it was.
fn assert_whole(report: &Value) {
    for (field, outcomes) in report["fields"].as_object().unwrap() {
        let kinds: Vec<&String> = outcomes.as_object().unwrap().keys().collect();
        assert_eq!(kinds, ["same"], "{field}");
    }
    assert_eq!(report["precursor_changed"], 0);
}

#[test]
fn a_massbank_record_keeps_its_peaks_credits_licence_and_identifier() {
    let (lib, r) = compare(Format::MassBank, MASSBANK);
    let report = &r["sources"][0]["report"];
    assert_whole(report);
    assert_eq!(report["fields"]["copyright"]["same"], 2);
    assert_eq!(report["fields"]["publication"]["same"], 1);
    assert_eq!(r["identifiers"]["leading_to_one_original"], 2);
    let first = (0..2)
        .find(|i| lib.meta(*i).unwrap().accession.ends_with('1'))
        .unwrap();
    let m = lib.meta(first).unwrap();
    assert_eq!(
        m.authors,
        "Rossi A, Bianchi B [Copyright (C) 2020 Invented Institute] \
         [Publication: Rossi A. Predicted and measured spectra. J. Invent. 1, 1 (2020). doi:10.0000/x.1]"
    );
    // the older name of the adduct line, and the key an InChI gives where the record states none
    assert_eq!(
        (m.adduct.as_str(), m.inchikey.as_str()),
        ("[M+H]+", "RYYVLZVUVIJVGH")
    );
    // peaks: the m/z as written, the intensities as fractions of the highest within the 16 bits
    let (mz, it) = lib.peaks(first).unwrap();
    assert_eq!(mz, [80.05123, 120.10001, 150.2]);
    for (a, b) in it.iter().zip([0.3, 1.0, 0.5]) {
        assert!((a - b).abs() <= 0.5 / 65535.0);
    }
    // the other one loses the noise and what stands at the precursor, and the report says so
    assert_eq!(
        report["peaks"],
        json!({"original": 7, "stored": 5, "spectra_with_every_peak": 1, "spectra_other_than_the_cleaned_original": 0})
    );
    let other = lib.meta(1 - first).unwrap();
    assert_eq!(other.adduct, "[M+H]+");
    assert_eq!(other.authors, "Rossi A [Copyright: Invented Institute]");
    assert_eq!(report["not_stored"]["CH$NAME (further names)"], 1);
}

#[test]
fn msnlib_and_gnps_records_name_their_makers_and_one_original() {
    let text = msnlib("fileA_ms2", "Fictacin A", "201.1")
        + &msnlib("fileB_ms2", "Fictacin B", "202.1")
        + &msnlib("fileC_ms2", "Fictacin C", "203.1")
            .replace("SPECTRUMID=1\n", "SPECTRUMID=CCMSLIB00000000001\n")
            .replace("PI=Anna Rossi", "PI=N/A");
    let (lib, r) = compare(Format::Mgf, &text);
    assert_whole(&r["sources"][0]["report"]);
    assert_eq!(r["identifiers"]["leading_to_one_original"], 3);
    let of = |i| lib.meta(i).unwrap();
    assert_eq!(of(0).accession, "mzspec:MSV000000000:fileA_ms2:1");
    assert_eq!(of(1).accession, "mzspec:MSV000000000:fileB_ms2:1");
    assert_eq!(of(0).authors, "Anna Rossi; Bruno Bianchi");
    // an identifier that is not a bare number stays, and an empty name is not a maker
    assert_eq!(of(2).accession, "CCMSLIB00000000001");
    assert_eq!(of(2).authors, "Bruno Bianchi");
}

#[test]
fn a_number_without_a_usi_and_stated_authors_stay_as_they_are() {
    let text = "BEGIN IONS\nSPECTRUMID=7\nPEPMASS=200\nPI=5.4\n70 4\nEND IONS\nBEGIN IONS\nPEPMASS=200\nAUTHORS=C D\nPI=Anna Rossi\n70 4\nEND IONS\n";
    let (s, _) = parse_all(Format::Mgf, text.as_bytes());
    assert_eq!(
        (s[0].meta.accession.as_str(), s[0].meta.authors.as_str()),
        ("7", "")
    );
    assert_eq!(s[1].meta.authors, "C D");
}

#[test]
fn the_report_sees_what_does_not_come_back() {
    let (mut s, _) = parse_all(Format::MassBank, MASSBANK.as_bytes());
    s[0].meta.authors = "Rossi A, Bianchi B".into();
    s[0].meta.license = "CC0".into();
    s[0].prec = 301.0;
    s[0].it[0] = 90.0;
    s[1].meta.accession = "elsewhere".into();
    let r =
        example::round_trip(&library(&s), vec![("x".into(), 500, Cursor::new(MASSBANK))]).unwrap();
    let report = &r["sources"][0]["report"];
    assert_eq!(report["in_package"], 1);
    assert_eq!(report["fields"]["copyright"], json!({"missing": 1}));
    assert_eq!(report["fields"]["license"], json!({"changed": 1}));
    assert_eq!(report["precursor_changed"], 1);
    assert_eq!(
        report["peaks"]["spectra_other_than_the_cleaned_original"],
        1
    );
    assert_eq!(r["identifiers"]["of_no_original"], 1);
}

#[test]
fn a_publication_about_predicted_spectra_does_not_make_a_library_predicted() {
    let first = MASSBANK.split_inclusive("//\n").next().unwrap();
    let (lib, _) = compare(Format::MassBank, first);
    assert_eq!(
        lib.info().kind,
        Some(mzlab_lib::libinfo::Kind::Experimental)
    );
}

/// GNPS writes many InChI between quotes and `N/A` where it has no structure: the first keeps its key, the second is no SMILES.
#[test]
fn a_quoted_inchi_gives_the_key_and_a_placeholder_is_no_structure() {
    let caffeine = "1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3";
    let read = |inchi: &str| {
        let text = format!(
            "BEGIN IONS\nNAME=Fictacin\nPEPMASS=195.1\nIONMODE=Positive\nSMILES=N/A\nINCHI={inchi}\nINCHIAUX=N/A\n80.1 10\n120.1 20\nEND IONS\n"
        );
        parse_all(Format::Mgf, text.as_bytes()).0.remove(0).meta
    };
    for inchi in [
        format!("InChI={caffeine}"),
        format!("\"InChI={caffeine}\""),
        caffeine.to_string(),
        format!("\"{caffeine}\""),
    ] {
        let m = read(&inchi);
        assert_eq!(m.inchikey, "RYYVLZVUVIJVGH", "{inchi}");
        assert_eq!(m.smiles, "");
    }
    assert_eq!(read("N/A").inchikey, "");
}
