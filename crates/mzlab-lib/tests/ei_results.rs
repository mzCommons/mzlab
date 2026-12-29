//! What an EI search lists: one compound per structure, compounds with many spectra beside the others, the retention index behind each score, and the
//! records of open libraries that name their molecular ion. Invented spectra.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::parse::{detect, parse_all};
use mzlab_lib::read::Library;
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::Value;

const NO_STRUCTURE: &str = "MOSFIJXAXDLOML-UHFFFAOYSA-N";

fn ei(name: &str, key: &str, first: f64, ri: Option<f64>) -> Spectrum {
    Spectrum {
        prec: 0.0,
        pol: 1,
        mz: vec![51.0, 65.0, 77.0, 91.0],
        it: vec![first, 120.0, 250.0, 999.0],
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            ..Meta::default()
        },
        rt: None,
        ri,
        ei: true,
        isolation: None,
    }
}

fn search(spectra: &[Spectrum], extra: &str) -> Vec<Value> {
    let (b, _) = build_in_memory(spectra, BuildOpts::default()).unwrap();
    let set = LibSet::new(vec![Library::open(b, 1 << 20).unwrap()]).unwrap();
    let q =
        format!("{{\"ei\":true,\"mz\":[51,65,77,91],\"it\":[60,120,250,999],\"pol\":1{extra}}}");
    let v: Value = serde_json::from_str(&match_text(&set, &q).unwrap()).unwrap();
    v["compounds"].as_array().unwrap().clone()
}

fn read(text: &str) -> (Vec<Spectrum>, u64) {
    let (s, st) = parse_all(detect("a.msp", text.as_bytes()).unwrap(), text.as_bytes());
    (s, st.dropped)
}

/// The key of the empty InChI is no identity, also in a package that already holds it.
#[test]
fn records_with_the_key_of_no_structure_stay_apart() {
    let c = search(
        &[
            ei("one", NO_STRUCTURE, 60.0, None),
            ei("two", NO_STRUCTURE, 70.0, None),
        ],
        "",
    );
    assert_eq!(c.len(), 2);
    assert!(c
        .iter()
        .all(|x| x["inchikey14"] == "" && x["spectra"][0]["inchikey"] == ""));
    let (s, _) = read(&format!(
        "Name: one\nIonization: EI\nInChIKey: {NO_STRUCTURE}\nNum Peaks: 1\n51 100\n\n"
    ));
    assert_eq!(s[0].meta.inchikey, "");
}

#[test]
fn a_compound_with_many_spectra_does_not_hide_the_next_one() {
    let mut s: Vec<Spectrum> = (0..10)
        .map(|i| ei("many", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", 60.0 + i as f64, None))
        .collect();
    s.push(ei("few", "CCCCCCCCCCCCCC-DDDDDDDDDD-N", 500.0, None));
    let c = search(&s, ",\"top\":2");
    assert_eq!(c.len(), 2, "{c:?}");
    assert_eq!(c[1]["name"], "few");
}

#[test]
fn a_hit_says_what_the_retention_index_did() {
    let s = [
        ei("near", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", 60.0, Some(1210.0)),
        ei("none", "CCCCCCCCCCCCCC-DDDDDDDDDD-N", 60.0, None),
    ];
    let c = search(&s, ",\"ri\":1200");
    let of = |n: &str| c.iter().find(|x| x["name"] == n).unwrap()["spectra"][0].clone();
    let (near, none) = (of("near"), of("none"));
    assert_eq!(
        (&near["ri"]["library"], &near["ri"]["delta"]),
        (&1210.0.into(), &(-10.0).into())
    );
    let alone = near["ri"]["spectrum_score"].as_f64().unwrap();
    let score = near["score"].as_f64().unwrap();
    assert!(
        (alone - 1.0).abs() < 1e-9
            && (score - alone * (1.0 + (-0.005f64).exp()) / 2.0).abs() < 1e-12
    );
    assert!(none["ri"]["library"].is_null() && none["ri"]["delta"].is_null());
    let kept = none["ri"]["spectrum_score"].as_f64().unwrap() * 0.75;
    assert!((none["score"].as_f64().unwrap() - kept).abs() < 1e-12);
    let c = search(&s, "");
    assert!(c.iter().all(|x| x["spectra"][0]["ri"]["delta"].is_null()));
}

/// A full EI scan that names its molecular ion has no precursor for the search; the fragments of a chosen ion keep theirs.
#[test]
fn only_an_msms_record_of_electron_ionisation_keeps_its_precursor() {
    let rec = |level: &str| {
        format!("Name: x\nPrecursorMZ: 200.1\nIonization: EI\nSpectrum_type: {level}\nNum Peaks: 1\n51 100\n\n")
    };
    let prec = |level: &str| read(&rec(level)).0[0].prec;
    assert_eq!((prec("MS1"), prec("MS"), prec("MS2")), (0.0, 0.0, 200.1));
}

/// `EI+` is electron ionisation too, and a library that states no MS level but the molecular ion holds full scans; any other precursor stays.
#[test]
fn a_library_that_writes_ei_plus_and_the_molecular_ion_is_found_by_the_ei_search() {
    let rec = |ion: &str, adduct: &str, level: &str| {
        format!("NAME: x\nPRECURSORMZ: 200.1\nPRECURSORTYPE: {adduct}\nSPECTRUMTYPE: {level}\nIONIZATION: {ion}\nNum Peaks: 1\n51\t100\n\n")
    };
    let of = |ion: &str, adduct: &str, level: &str| {
        let s = read(&rec(ion, adduct, level)).0;
        (s[0].ei, s[0].prec)
    };
    for ion in ["EI+", "EI+ ", "EI", "EI(+)", "GC-EI"] {
        for adduct in ["[M]+", "[M]+.", "[M]+*", "M+"] {
            assert_eq!(of(ion, adduct, "Centroid"), (true, 0.0), "{ion} {adduct}");
        }
    }
    assert_eq!(of("EI+", "[M]+", "MS2"), (true, 200.1));
    assert_eq!(of("EI+", "[M-CH3]+", "Centroid"), (true, 200.1));
    assert_eq!(of("ESI+", "[M]+", "Centroid"), (false, 200.1));
}

/// The level can stand in a field of its own (`MSLEVEL`, the word of the MGF libraries): 2 keeps the precursor, 1 is a full scan whatever the adduct.
#[test]
fn an_ms_level_field_counts_as_the_spectrum_type_does() {
    let of = |adduct: &str, level: &str| {
        let text = format!("NAME: x\nPRECURSORMZ: 200.1\nPRECURSORTYPE: {adduct}\nIONIZATION: EI+\n{level}Num Peaks: 1\n51\t100\n\n");
        read(&text).0[0].prec
    };
    for level in [
        "MSLEVEL: 2\n",
        "MS_level: MS2\n",
        "SPECTRUMTYPE: Centroid\nMSLEVEL: 2\n",
    ] {
        assert_eq!(of("[M]+", level), 200.1, "{level}");
    }
    for level in ["", "MSLEVEL: 1\n", "MSLEVEL: N/A\n"] {
        assert_eq!(of("[M]+", level), 0.0, "{level}");
    }
    assert_eq!(
        (of("[M-CH3]+", "MSLEVEL: 1\n"), of("[M-CH3]+", "")),
        (0.0, 200.1)
    );
    // an MS/MS record of a catalogue that lost its precursor is not a GC-EI entry
    let (s, dropped) = read("NAME: x\nMW: 200\nMSLEVEL: 2\nNum Peaks: 1\n51\t100\n\n");
    assert_eq!((s.len(), dropped), (0, 1));
}

/// The same rule in the MassBank record format, which names the level `MS_TYPE`; an ESI record keeps its precursor at every level.
#[test]
fn a_massbank_record_of_a_full_ei_scan_has_no_precursor() {
    let prec = |level: &str, ionisation: &str| {
        let text = format!(
            "ACCESSION: MSBNK-Test-T1\nCH$NAME: x\nAC$MASS_SPECTROMETRY: MS_TYPE {level}\nAC$MASS_SPECTROMETRY: ION_MODE POSITIVE\n\
             AC$MASS_SPECTROMETRY: IONIZATION {ionisation}\nMS$FOCUSED_ION: PRECURSOR_M/Z 200.1\nPK$NUM_PEAK: 1\nPK$PEAK: m/z int. rel.int.\n  51 100 999\n//\n"
        );
        parse_all(detect("a.txt", text.as_bytes()).unwrap(), text.as_bytes()).0[0].prec
    };
    assert_eq!((prec("MS", "EI"), prec("MS1", "EI")), (0.0, 0.0));
    assert_eq!((prec("MS2", "EI"), prec("MS", "ESI")), (200.1, 200.1));
}

#[test]
fn the_amdis_export_of_mzlab_reads_back() {
    // the text `specexport::amdis` writes (its own test holds the same lines)
    let text = "Name: gc.mzML_scan_7\nRT: 8.2500\nComments: RT=8.2500 min; EI; nominal mass; base peak 999\nNum Peaks: 3\n43 500; 57 999; 91 500;\n";
    let (s, dropped) = read(text);
    assert_eq!((s.len(), dropped), (1, 0), "{text}");
    assert!(s[0].ei && s[0].prec == 0.0 && s[0].mz.len() == 3);
    let (s, _) = read("Name: y\nInstrument_type: GC-EI-TOF\nNum Peaks: 1\n51 100\n\n");
    assert!(s[0].ei);
    // a comment that only holds the letters is not a statement
    let (s, dropped) = read("Name: z\nComments: protein\nNum Peaks: 1\n51 100\n\n");
    assert_eq!((s.len(), dropped), (0, 1));
}
