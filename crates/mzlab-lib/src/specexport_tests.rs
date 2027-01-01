use super::*;

const SPEC: &str = r#"{"mz":[138.0662,110.0713,195.0877,123.0553,0],"it":[100000,12000,30000,8000,0],"prec":195.0877,"rt":5.2,"sid":12,"file":"x.mzML","polarity":1,"ce":35,"nce":true,"act":"hcd"}"#;
const MB: &str = r#"{"name":"Caffeine","smiles":"Cn1cnc2c1c(=O)n(C)c(=O)n2C","inchikey":"RYYVLZVUVIJVGH-UHFFFAOYSA-N","formula":"C8H10N4O2","contributor":"Example_Lab","id":"EX000001","authors":"A. Author","license":"CC BY","instrument":"Q Exactive","itype":"LC-ESI-QFT","adduct":"[M+H]+","date":"2026.01.15"}"#;

fn doc(format: &str, p: &str, s: &str) -> Value {
    parse(export_text(format, p, s).unwrap().as_bytes()).unwrap()
}

fn text(d: &Value) -> String {
    d.get("text").and_then(Value::str).unwrap().to_string()
}

#[test]
fn mgf_keeps_the_digits_of_the_page_writer() {
    let t = text(&doc("mgf", "{}", SPEC));
    assert!(t.starts_with("BEGIN IONS\nTITLE=scan=12 rt=5.2000 file=x.mzML\nRTINSECONDS=312.00\nPEPMASS=195.0877\nCHARGE=1+\nIONMODE=Positive\n138.06620 100000.0\n"));
    assert!(t.ends_with("0.00000 0.0\nEND IONS\n"));
}

#[test]
fn msp_assumes_the_adduct_and_says_so() {
    let d = doc("msp", "{}", SPEC);
    assert!(text(&d).contains("PRECURSORTYPE: [M+H]+\nIONMODE: Positive\nRETENTIONTIME: 5.2000\nComment: PRECURSORTYPE assumed from the polarity\nNum Peaks: 5\n"));
    assert_eq!(
        d.get("adduct").unwrap().get("source").and_then(Value::str),
        Some("assumed")
    );
    assert_eq!(
        d.get("warnings")
            .unwrap()
            .at(0)
            .unwrap()
            .get("key")
            .and_then(Value::str),
        Some("warn.export.adductAssumed")
    );
    let d = doc("msp", r#"{"adduct":"[M+Na]+"}"#, SPEC);
    assert!(text(&d).contains("PRECURSORTYPE: [M+Na]+\n") && !text(&d).contains("Comment:"));
}

#[test]
fn low_resolution_drops_the_names() {
    let s = r#"{"mz":[1],"it":[2],"sid":1,"file":"f","title_extra":"X","name_extra":"Y"}"#;
    assert!(text(&doc("mgf", "{}", s)).contains("X"));
    assert!(!text(&doc("mgf", r#"{"lr":true}"#, s)).contains("X"));
    assert!(!text(&doc("msp", r#"{"lr":true}"#, s)).contains("_Y"));
}

#[test]
fn massbank_is_checked_and_written() {
    let d = doc("massbank", MB, SPEC);
    let t = text(&d);
    assert!(t.starts_with("ACCESSION: MSBNK-Example_Lab-EX000001\nRECORD_TITLE: Caffeine; LC-ESI-QFT; MS2; CE: 35 % (nominal); [M+H]+\nDATE: 2026.01.15\n"));
    assert!(
        t.contains("CH$EXACT_MASS: 194.080376\n")
            && t.contains("  110.0713 12000.0 120\n")
            && t.contains("  138.0662 100000.0 999\n  195.0877 30000.0 300\n//\n")
    );
    let bad = doc(
        "massbank",
        r#"{"name":"","adduct":"[M-H]-","license":"MIT"}"#,
        SPEC,
    );
    assert!(bad.get("text").unwrap().is_null());
    let keys: Vec<&str> = bad
        .get("errors")
        .unwrap()
        .arr()
        .iter()
        .map(|e| e.get("key").and_then(Value::str).unwrap())
        .collect();
    assert!(
        keys.contains(&"err.export.name")
            && keys.contains(&"err.export.polarity")
            && keys.contains(&"err.export.license")
    );
}

#[test]
fn massbank_names_the_ion_source_of_the_instrument_type() {
    let of = |itype: &str| doc("massbank", &MB.replace("LC-ESI-QFT", itype), SPEC);
    for (itype, source) in [
        ("LC-ESI-QFT", "ESI"),
        ("GC-EI-QQ", "EI"),
        ("LC-APCI-QTOF", "APCI"),
        ("MALDI-TOF", "MALDI"),
    ] {
        let t = text(&of(itype));
        let line = format!("AC$MASS_SPECTROMETRY: IONIZATION {source}\n");
        assert!(t.contains(&line), "{itype}: {t}");
    }
    for bad in ["LC-ESI-", "LC-XYZ-QTOF", "QTOF"] {
        assert!(of(bad).get("text").unwrap().is_null(), "{bad}");
    }
}

#[test]
fn the_suggested_instrument_type_follows_the_source() {
    let of = |json: &str| {
        let d = parse(options_text(json).unwrap().as_bytes()).unwrap();
        d.get("instrument_type")
            .and_then(Value::str)
            .unwrap()
            .to_string()
    };
    assert_eq!(of(r#"["quadrupole","orbitrap"]"#), "LC-ESI-QFT");
    assert_eq!(
        of(r#"{"analyzers":["time-of-flight"],"source":"EI"}"#),
        "GC-EI-QTOF"
    );
    assert_eq!(of(r#"{"analyzers":[],"source":"APCI"}"#), "LC-APCI-");
}

#[test]
fn massbank_warns_about_a_far_precursor() {
    let s = SPEC.replace("195.0877,\"rt\"", "196.0877,\"rt\"");
    let d = doc("massbank", MB, &s);
    let w = d.get("warnings").unwrap().at(0).unwrap();
    assert_eq!(
        w.get("key").and_then(Value::str),
        Some("warn.export.precMismatch")
    );
}

#[test]
fn sirius_block_and_the_skipped() {
    let s = r#"{"spectra":[{"name":"example feature","prec":195.0877,"rt":5.2,"adduct":"[M+H]+","formula":"C8H10N4O2","ms1":{"mz":[195.0877,196.091],"it":[100000,9000]},"mz":[110.0713,138.0662,0],"it":[12000,100000,0],"ce":35},{"name":"none","prec":100,"mz":[],"it":[]}]}"#;
    let d = doc("sirius", "{}", s);
    assert_eq!(text(&d), "# mzLab export for SIRIUS 6 (.ms). Spectra only; nothing here is an identification.\n\n>compound example_feature\n>parentmass 195.0877\n>ionization [M+H]+\n>formula C8H10N4O2\n>rt 312s\n>ms1\n195.0877 100000\n196.091 9000\n>collision 35\n110.0713 12000\n138.0662 100000\n");
    assert_eq!(
        d.get("warnings")
            .unwrap()
            .at(0)
            .unwrap()
            .get("key")
            .and_then(Value::str),
        Some("warn.export.skipped")
    );
}

#[test]
fn unknown_format_and_input() {
    assert_eq!(
        export_text("xyz", "{}", SPEC).unwrap_err().key,
        "err.export.format"
    );
    assert_eq!(
        export_text("mgf", "{}", "{}").unwrap_err().key,
        "err.export.input"
    );
}

#[test]
fn the_adduct_names_are_in_the_engine_table() {
    for a in ADDUCTS {
        assert!(adduct_shift(a).is_some(), "{a}");
    }
    assert!((adduct_shift("[M+Na]+").unwrap().0 - 22.98922070).abs() < 1e-6);
}

#[test]
fn amdis_writes_nominal_masses_on_a_999_scale() {
    let s = r#"{"mz":[43.02,43.4,57.07,91.05,0],"it":[500,500,2000,1000,5],"rt":8.25,"sid":7,"file":"gc.mzML","polarity":1}"#;
    let d = doc("amdis", "{}", s);
    assert_eq!(
        text(&d),
        "Name: gc.mzML_scan_7\nRT: 8.2500\nComments: RT=8.2500 min; EI; nominal mass; base peak 999\nNum Peaks: 3\n43 500; 57 999; 91 500;\n"
    );
    assert!(d.get("adduct").unwrap().is_null());
    let e = doc("amdis", "{}", r#"{"mz":[0],"it":[0]}"#);
    assert_eq!(text(&e), "");
    assert_eq!(
        e.get("warnings")
            .unwrap()
            .at(0)
            .unwrap()
            .get("key")
            .and_then(Value::str),
        Some("warn.export.skipped")
    );
}

/// A scan with no precursor, or of electron ionisation, has no protonated molecule; an ion the user names is still written.
#[test]
fn msp_assumes_no_ion_without_a_precursor_or_for_ei() {
    let of = |extra: &str, p: &str| {
        let s = format!(
            r#"{{"mz":[77,91],"it":[250,999],"polarity":1,"sid":7,"file":"a.mzML"{extra}}}"#
        );
        let d = doc("msp", p, &s);
        (
            text(&d),
            d.get("adduct").unwrap().is_null(),
            d.get("warnings").unwrap().arr().len(),
        )
    };
    let (t, none, warned) = of("", "{}");
    assert_eq!(
        t,
        "NAME: a.mzML_scan_7\nIONMODE: Positive\nNum Peaks: 2\n77.00000 250.0\n91.00000 999.0\n\n"
    );
    assert!(none && warned == 0);
    let (t, none, warned) = of(r#","prec":120.1,"ei":true"#, "{}");
    assert!(
        t.contains("PRECURSORMZ: 120.1\nIONIZATION: EI\nIONMODE: Positive\n"),
        "{t}"
    );
    assert!(none && warned == 0 && !t.contains("[M+H]+"));
    let (t, none, _) = of(r#","ei":true"#, r#"{"adduct":"[M+Na]+"}"#);
    assert!(
        t.contains("PRECURSORTYPE: [M+Na]+\nIONIZATION: EI\n") && !none,
        "{t}"
    );
}

#[test]
fn amdis_leaves_an_unknown_time_out() {
    let s = r#"{"mz":[91],"it":[10],"sid":7,"file":"gc.mzML"}"#;
    assert_eq!(
        text(&doc("amdis", "{}", s)),
        "Name: gc.mzML_scan_7\nComments: EI; nominal mass; base peak 999\nNum Peaks: 1\n91 999;\n"
    );
}

#[test]
fn a_charge_gives_its_own_ion_and_weak_peaks_keep_their_value() {
    let s = r#"{"mz":[100.5,300.25],"it":[1,0.04],"prec":400.2,"polarity":-1,"charge":2,"rt":1,"sid":3,"file":"a.mzML"}"#;
    let mgf = text(&doc("mgf", "{}", s)).to_string();
    assert!(
        mgf.contains("CHARGE=2-\nIONMODE=Negative\n100.50000 1.00\n300.25000 0.04\n"),
        "{mgf}"
    );
    let msp = text(&doc("msp", "{}", s)).to_string();
    assert!(msp.contains("PRECURSORTYPE: [M-2H]2-\n"), "{msp}");
    let table = r#"{"features":[{"id":"1","mz":400.2,"rt":1,"polarity":1,"charge":2,"ms2":{"mz":[100.5],"it":[1000]}},{"id":"2","mz":250.1,"rt":1,"polarity":1,"ms2":{"mz":[100.5],"it":[1000]}}]}"#;
    let d = doc("sirius", "{}", table);
    let ms = text(&d);
    assert!(
        ms.contains("\n# >compound feature_1\n") && ms.contains("\n# >ionization [M+2H]2+\n"),
        "{ms}"
    );
    assert!(
        ms.contains("\n>compound feature_2\n") && ms.contains("\n>ionization [M+H]+\n"),
        "{ms}"
    );
    let keys: Vec<_> = d.get("warnings").unwrap().arr().iter().collect();
    let last = keys.last().unwrap();
    assert_eq!(
        last.get("key").and_then(Value::str),
        Some("warn.export.siriusCharge")
    );
}

#[test]
fn an_unknown_time_is_left_out_and_an_msp_record_ends_with_an_empty_line() {
    let s = r#"{"mz":[100.5],"it":[10],"prec":200.1,"polarity":1,"sid":3,"file":"a.mzML"}"#;
    let mgf = text(&doc("mgf", "{}", s));
    assert!(
        mgf.starts_with("BEGIN IONS\nTITLE=scan=3 file=a.mzML\nPEPMASS=200.1\n"),
        "{mgf}"
    );
    let two = format!(r#"{{"spectra":[{s},{s}]}}"#);
    let msp = text(&doc("msp", "{}", &two));
    assert!(!msp.contains("RETENTIONTIME"), "{msp}");
    // mzmine keeps a record when it meets the empty line after its peaks: one after each record, the last too
    assert_eq!(msp.matches("100.50000 10.0\n\n").count(), 2, "{msp}");
    assert!(msp.ends_with("10.0\n\n"), "{msp}");
}

/// What mzLab writes for a GC-MS scan is an EI library record when it is read back: same peaks, no precursor, no time when none was known.
#[test]
fn the_exported_file_of_an_ei_scan_is_read_back() {
    let scan =
        r#"{"mz":[77,91,120],"it":[250,999,300],"polarity":1,"sid":7,"file":"a.mzML","ei":true}"#;
    for format in ["msp", "amdis"] {
        let t = text(&doc(format, "{}", scan));
        let (s, stats) = crate::parse::parse_all(crate::parse::Format::Msp, t.as_bytes());
        assert_eq!((s.len(), stats.dropped), (1, 0), "{format}");
        assert_eq!((s[0].ei, s[0].prec, s[0].rt), (true, 0.0, None), "{format}");
        assert_eq!(s[0].mz, [77.0, 91.0, 120.0], "{format}");
    }
}

/// A library is searched by the names of its records: the compound given with the parameters is in the file and is read back; without it nothing changes (#7515).
#[test]
fn the_compound_given_to_an_export_names_its_library_record() {
    let spectrum =
        r#"{"mz":[43,57,91],"it":[500,999,500],"rt":8.25,"sid":"7","file":"gc.mzML","ei":true}"#;
    let read = |t: &str| {
        use crate::parse::{detect, parse_all};
        parse_all(detect("a.msp", t.as_bytes()).unwrap(), t.as_bytes())
    };
    let write = |format: &str, params: &str| {
        let doc = super::export_text(format, params, spectrum).expect("an export");
        let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
        v.get("text").unwrap().str().unwrap().to_string()
    };
    let compound = r#"{"name":"Compound A","formula":"C10H22","inchikey":"DIOQZVSQGTUSAI-UHFFFAOYSA-N","smiles":"CCCCCCCCCC"}"#;
    let (s, _) = read(&write("msp", compound));
    let m = &s[0].meta;
    assert_eq!(
        (m.name.as_str(), m.formula.as_str()),
        ("Compound A", "C10H22")
    );
    assert_eq!(
        (m.inchikey.as_str(), m.smiles.as_str()),
        ("DIOQZVSQGTUSAI-UHFFFAOYSA-N", "CCCCCCCCCC")
    );
    let amdis = write("amdis", compound);
    assert!(
        amdis.starts_with("Name: Compound A\nFormula: C10H22\nRT: 8.2500\n"),
        "{amdis}"
    );
    assert_eq!(read(&amdis).0[0].meta.name, "Compound A");
    for format in ["msp", "amdis"] {
        let plain = write(format, "{}");
        assert!(
            plain.to_lowercase().starts_with("name: gc.mzml_scan_7\n"),
            "{plain}"
        );
        assert!(!plain.to_lowercase().contains("formula"), "{plain}");
    }
}
