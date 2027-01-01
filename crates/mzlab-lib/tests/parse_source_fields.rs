//! Fields of the GNPS and MSnLib MGF files: an InChI without a key gives the first block, the GNPS instrument and adduct are kept.
use mzlab_lib::parse::{parse_all, Format};

const GNPS: &str = "BEGIN IONS
PEPMASS=195.0877
CHARGE=1
MSLEVEL=2
SOURCE_INSTRUMENT=LC-ESI-qTof
IONMODE=Positive
NAME=Caffeine M+H
SMILES=Cn1cnc2c1c(=O)n(C)c(=O)n2C
INCHI=InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3
INCHIAUX=N/A
SPECTRUMID=CCMSLIB00000000001
110.07 12
138.07 100
END IONS
BEGIN IONS
PEPMASS=195.0877
IONMODE=Positive
NAME=Unknown compound
INCHI=N/A
INCHIAUX=N/A
110.07 12
END IONS
BEGIN IONS
PEPMASS=195.0877
IONMODE=Positive
NAME=Caffeine [M+H]+
ADDUCT=[M+Na]+
INCHIKEY=RYYVLZVUVIJVGH-UHFFFAOYSA-N
INCHI=InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3
110.07 12
END IONS
";

#[test]
fn an_inchi_alone_gives_the_first_block_and_the_gnps_fields_are_kept() {
    let (out, st) = parse_all(Format::Mgf, GNPS.as_bytes());
    assert_eq!(st.read, 3);
    let m = &out[0].meta;
    assert_eq!(m.inchikey, "RYYVLZVUVIJVGH");
    assert_eq!(
        (m.instrument.as_str(), m.adduct.as_str()),
        ("LC-ESI-qTof", "M+H")
    );
    assert_eq!(m.accession, "CCMSLIB00000000001");
    // no InChI, no key; a name that does not end in an adduct keeps the adduct empty
    assert_eq!(
        (out[1].meta.inchikey.as_str(), out[1].meta.adduct.as_str()),
        ("", "")
    );
    // a key and an adduct given by the record win over the InChI and the name
    assert_eq!(out[2].meta.inchikey, "RYYVLZVUVIJVGH-UHFFFAOYSA-N");
    assert_eq!(out[2].meta.adduct, "[M+Na]+");
}

#[test]
fn a_word_that_only_looks_like_an_adduct_is_not_one() {
    for (name, adduct) in [
        ("Compound M", ""),
        ("M+H", ""),
        ("Vitamin M-3", ""),
        ("Caffeine M+2H", "M+2H"),
        ("alpha [M+H]+", "[M+H]+"),
        ("Mono-ethyl phthalate", ""),
    ] {
        let t = format!("BEGIN IONS\nPEPMASS=100\nNAME={name}\n50 10\nEND IONS\n");
        let (out, _) = parse_all(Format::Mgf, t.as_bytes());
        assert_eq!(out[0].meta.adduct, adduct, "{name}");
    }
}

#[test]
fn an_adduct_in_the_name_sets_the_polarity_and_a_placeholder_key_gives_way_to_the_inchi() {
    let mgf = "BEGIN IONS
PEPMASS=195.0877
NAME=Caffeine [M-H]-
INCHIKEY=N/A
INCHI=InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3
110.07 12
END IONS
BEGIN IONS
PEPMASS=195.0877
NAME=Caffeine [M-H]-
ADDUCT=[M+H]+
IONMODE=Negative
INCHIKEY=NA
110.07 12
END IONS
";
    let (out, st) = parse_all(Format::Mgf, mgf.as_bytes());
    assert_eq!(st.read, 2);
    // no mode or charge field: the adduct at the end of the name decides, like an explicit ADDUCT line would
    assert_eq!((out[0].pol, out[0].meta.adduct.as_str()), (-1, "[M-H]-"));
    assert_eq!(out[0].meta.inchikey, "RYYVLZVUVIJVGH");
    // an explicit mode wins over the adduct; a placeholder key with no InChI stays empty
    assert_eq!(out[1].pol, -1);
    assert_eq!(out[1].meta.inchikey, "");
}

#[test]
fn the_library_files_of_mzmine_and_ms_dial_keep_key_energy_and_adduct() {
    // mzmine: the key in `INCHIAUX`, the energies as a list
    let mgf = "BEGIN IONS
NAME=Fictacin A
INCHIAUX=AAAAAAAAAAAAAA-BBBBBBBBBB-N
INCHI=InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3
ADDUCT=[M+H]+
PEPMASS=251.1234
COLLISION_ENERGY=[20.0,40.0]
Num peaks=1
100.05 5000
END IONS
BEGIN IONS
NAME=Fictacin B
INCHIAUX=see the notes
PEPMASS=251.1234
COLLISION_ENERGY=[30.0]
100.05 5000
END IONS
";
    let (out, _) = parse_all(Format::Mgf, mgf.as_bytes());
    assert_eq!(out[0].meta.inchikey, "AAAAAAAAAAAAAA-BBBBBBBBBB-N");
    assert_eq!(out[0].meta.ce, "20.0,40.0");
    assert_eq!(
        (out[1].meta.inchikey.as_str(), out[1].meta.ce.as_str()),
        ("", "30.0")
    );
    let json = r#"{"compound_name":"Fictacin A","precursor_mz":251.1234,"collision_energy":[20.0,40.0],"peaks":[[100.05,5000.0]]}"#;
    let (out, _) = parse_all(Format::Json, json.as_bytes());
    assert_eq!(out[0].meta.ce, "20.0, 40.0");
    // MS-DIAL: the adduct in `ION`
    let msdial = "BEGIN IONS\nTITLE=Unknown|ID=4\nPEPMASS=251.1234\nION=[M+Na]+\nCHARGE=1+\nRTINMINUTES=3.5\n100.05 5000\nEND IONS\n";
    let (out, _) = parse_all(Format::Mgf, msdial.as_bytes());
    assert_eq!(
        (out[0].meta.adduct.as_str(), out[0].rt),
        ("[M+Na]+", Some(3.5))
    );
}

#[test]
fn a_precursor_stated_only_in_the_comments_is_read() {
    let record = "Name: Testacin\nPrecursor_type: [M-H]-\nIon_mode: N\nComments: \"x=1\" \"pepmass=301.125\" \"precursor ppm=0.4\"\nNum Peaks: 1\n110.07 12\n";
    let (out, st) = parse_all(Format::Msp, record.as_bytes());
    assert_eq!((st.read, st.no_prec), (1, 0));
    assert_eq!((out[0].prec, out[0].ei), (301.125, false));
    // a precursor field wins
    let both = record.replace("Ion_mode: N", "Ion_mode: N\nPrecursorMZ: 299.5");
    assert_eq!(parse_all(Format::Msp, both.as_bytes()).0[0].prec, 299.5);
    let neither = record.replace("pepmass=301.125", "exact mass=302.1");
    assert_eq!(parse_all(Format::Msp, neither.as_bytes()).1.no_prec, 1);
}
