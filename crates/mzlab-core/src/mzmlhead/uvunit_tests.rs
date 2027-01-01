//! Detector numbers of converted mzML: micro-AU from msconvert and ThermoRawFileParser become mAU and the CAD of msconvert becomes
//! picoampere again, every other file reads as it is. Invented values.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::super::{find, find_tag};
use super::*;
use crate::itemroutes::{pda_spectrum, pda_trace};
use crate::mzml_dad::tests::{b64, mz};

const PWIZ: &str = "MS:1000615";
const TRFP: &str = "MS:1003145";
const THERMO: &str = "MS:1000563";
const WATERS: &str = "MS:1000526";
const COUNTS: &str = "MS:1000131";
const ABSORBANCE: &str = "UO:0000269";

fn array(acc: &str, unit: (&str, &str), vals: &[f64]) -> String {
    format!(
        "<binaryDataArray encodedLength=\"1\"><cvParam accession=\"MS:1000523\"/><cvParam accession=\"{acc}\" unitAccession=\"{}\" unitName=\"{}\"/><binary>{}</binary></binaryDataArray>",
        unit.0,
        unit.1,
        b64(vals, true, false)
    )
}

fn unit_name(acc: &str) -> &'static str {
    match acc {
        COUNTS => "number of detector counts",
        _ => "absorbance unit",
    }
}

/// A chromatogram of two points (3000 and 4000) typed `term`, with intensities in `unit`.
fn trace(id: &str, term: &str, unit: (&str, &str)) -> String {
    format!(
        "<chromatogram index=\"0\" id=\"{id}\" defaultArrayLength=\"2\"><cvParam accession=\"{term}\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram>",
        array("MS:1000595", ("UO:0000031", "minute"), &[0.0, 0.01]),
        array("MS:1000515", unit, &[3000.0, 4000.0])
    )
}

/// An mzML of `software` from `format` data with two optical spectra at 200 and 201 nm (5000 7000, then 1000 2000) in `unit`.
fn file(software: &str, format: &str, unit: &str, user: &str, chroms: &[String]) -> Vec<u8> {
    let row = |i: usize, v: [f64; 2]| {
        format!(
            "<spectrum index=\"{i}\" id=\"uv={i}\" defaultArrayLength=\"2\"><cvParam accession=\"MS:1000804\"/><cvParam accession=\"MS:1000016\" value=\"{}\" unitName=\"minute\"/>{user}<binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></spectrum>",
            i as f64 * 0.01,
            array("MS:1000617", ("UO:0000018", "nanometer"), &[200.0, 201.0]),
            array("MS:1000515", (unit, unit_name(unit)), &v)
        )
    };
    format!(
        "<mzML><fileDescription><sourceFileList count=\"1\"><sourceFile><cvParam accession=\"{format}\"/></sourceFile></sourceFileList></fileDescription><softwareList count=\"1\"><software id=\"s\"><cvParam accession=\"{software}\"/></software></softwareList><run><spectrumList count=\"2\">{}{}</spectrumList><chromatogramList count=\"{}\">{}</chromatogramList></run></mzML>",
        row(0, [5000.0, 7000.0]),
        row(1, [1000.0, 2000.0]),
        chroms.len(),
        chroms.concat()
    )
    .into_bytes()
}

fn first_spectrum(bytes: Vec<u8>) -> String {
    pda_spectrum(&mut mz(bytes), 0.0, 0.0).unwrap()
}

fn listed(m: &mut Mzml<Vec<u8>>) -> Vec<Chrom> {
    let mut list = m.chromatograms(0).unwrap();
    let writer = m.writer().unwrap();
    let spans: Vec<(u64, u64)> = {
        let bytes = m.r.clone();
        let mut at = 0;
        let mut out = vec![];
        while let Some(a) = find_tag(&bytes, b"<spectrum", at) {
            let b = find(&bytes, b"</spectrum>", a).unwrap() + 11;
            out.push((a as u64, b as u64));
            at = b;
        }
        out
    };
    list.extend(Chrom::of_uv_spectra(&list, &spans, writer));
    list
}

#[test]
fn optical_counts_of_msconvert_are_micro_au() {
    for format in [THERMO, WATERS] {
        let json = first_spectrum(file(PWIZ, format, COUNTS, "", &[]));
        assert!(json.contains("\"mau\":[5.0000,7.0000]"), "{json}");
    }
}

#[test]
fn optical_absorbance_of_thermorawfileparser_is_micro_au() {
    let json = first_spectrum(file(TRFP, THERMO, ABSORBANCE, "", &[]));
    assert!(json.contains("\"mau\":[5.0000,7.0000]"), "{json}");
}

#[test]
fn every_other_optical_spectrum_is_read_as_written() {
    let ours = "<userParam name=\"intensity unit\" value=\"mAU\"/>";
    for bytes in [
        // mzLab's own rewrite of a converted file
        file(PWIZ, THERMO, ABSORBANCE, ours, &[]),
        file(TRFP, THERMO, ABSORBANCE, ours, &[]),
        // another program, or a converter on data of another vendor
        file("MS:1000799", THERMO, ABSORBANCE, "", &[]),
        file(PWIZ, "MS:1000562", COUNTS, "", &[]),
    ] {
        let json = first_spectrum(bytes);
        assert!(json.contains("\"mau\":[5000.0000,7000.0000]"), "{json}");
    }
}

#[test]
fn a_single_channel_of_msconvert_is_not_the_total() {
    let absorbance = (ABSORBANCE, "absorbance unit");
    let chroms = [
        trace("UV 2", "MS:1000813", absorbance),
        trace("CAD 1", "MS:1000235", ("UO:0010054", "picoampere")),
    ];
    let bytes = file(PWIZ, THERMO, COUNTS, "", &chroms);
    let mut m = mz(bytes);
    let list = listed(&mut m);
    let total = Chrom::first_pda(&list).unwrap();
    assert!(total.sums_spectra(), "{list:?}");
    // the sum of each spectrum, in mAU
    let json = pda_trace(&mut m, &list).unwrap();
    assert!(json.contains("\"y\":[12"), "{json}");
    let uv = &list[0];
    assert_eq!((uv.kind.as_str(), list[1].kind.as_str()), ("pda", "analog"));
    assert_eq!(m.chromatogram(uv).unwrap().1, vec![3.0, 4.0]);
    assert_eq!(m.chromatogram_unit(uv).unwrap(), "mAU");
    let (_, y, unit) = m.chromatogram_with_unit(uv).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3.0, 4.0], "mAU"));
}

#[test]
fn a_total_trace_of_another_program_stays() {
    let chroms = [trace("TWC", "MS:1000812", (ABSORBANCE, "absorbance unit"))];
    let mut m = mz(file(PWIZ, "MS:1000562", ABSORBANCE, "", &chroms));
    let list = listed(&mut m);
    assert_eq!(list.len(), 1);
    assert_eq!(m.chromatogram(&list[0]).unwrap().1, vec![3000.0, 4000.0]);
    // msconvert calls the mAU of a SCIEX TWC "absorbance unit": the numbers stay, the name is corrected
    assert_eq!(m.chromatogram_unit(&list[0]).unwrap(), "mAU");
}

#[test]
fn counts_of_an_unknown_writer_are_named_as_counts() {
    for (software, unknown) in [("MS:1000799", true), (PWIZ, false)] {
        let mut m = mz(file(software, THERMO, COUNTS, "", &[]));
        let list = listed(&mut m);
        assert_eq!(m.uv_counts(&list[0]).unwrap(), unknown, "{software}");
    }
}

#[test]
fn the_cad_of_msconvert_is_picoampere_again() {
    let cad = [trace("CAD 1", "MS:1000235", ("UO:0010054", "picoampere"))];
    let mut m = mz(file(PWIZ, THERMO, COUNTS, "", &cad));
    let c = m.chromatograms(0).unwrap().remove(0);
    assert_eq!(m.chromatogram(&c).unwrap().1, vec![3e9, 4e9]);
    assert_eq!(m.chromatogram_unit(&c).unwrap(), "pA");
    let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3e9, 4e9], "pA"));
    // another writer, or msconvert on data of another vendor
    for (software, format) in [(TRFP, THERMO), ("MS:1000799", THERMO), (PWIZ, WATERS)] {
        let mut m = mz(file(software, format, COUNTS, "", &cad));
        let c = m.chromatograms(0).unwrap().remove(0);
        let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
        assert_eq!((y, unit.as_str()), (vec![3000.0, 4000.0], "picoampere"));
    }
}

#[test]
fn the_writer_is_read_from_the_software_and_source_file_lists_alone() {
    let counts = |head: &str| {
        let w = Writer::of(head);
        (w.pwiz, w.thermo)
    };
    // a comment, or a term of another element, says nothing
    let commented = format!("<!-- <software><cvParam accession=\"{PWIZ}\"/></software> -->");
    assert_eq!(counts(&commented), (false, false));
    let elsewhere = format!(
        "<dataProcessing><cvParam accession=\"{PWIZ}\"/></dataProcessing><cvParam accession=\"{THERMO}\"/>"
    );
    assert_eq!(counts(&elsewhere), (false, false));
    // single quotes are XML too
    let single = format!(
        "<sourceFile id='f'><cvParam accession='{THERMO}'/></sourceFile><software id='s'><cvParam accession='{PWIZ}'/></software>"
    );
    assert_eq!(counts(&single), (true, true));
    // terms given through a param group
    let grouped = format!(
        "<referenceableParamGroup id=\"g\"><cvParam accession=\"{PWIZ}\"/></referenceableParamGroup><software id=\"s\"><referenceableParamGroupRef ref=\"g\"/></software>"
    );
    assert_eq!(counts(&grouped), (true, false));
    // mzML 1.0 names the software with `softwareParam`
    let old = format!("<software id=\"s\"><softwareParam accession=\"{PWIZ}\"/></software>");
    assert_eq!(counts(&old), (true, false));
    // the list of the groups comes after `fileDescription`, so the reference is read before the group
    let later = format!(
        "<sourceFile id=\"f\"><referenceableParamGroupRef ref=\"g\"/></sourceFile><referenceableParamGroup id=\"g\"><cvParam accession=\"{THERMO}\"/></referenceableParamGroup>"
    );
    assert_eq!(counts(&later), (false, true));
}

#[test]
fn a_unit_without_a_name_is_read_from_its_accession() {
    let chroms = [trace("UV 2", "MS:1000813", (ABSORBANCE, ""))];
    let mut m = mz(file(PWIZ, THERMO, COUNTS, "", &chroms));
    let c = m.chromatograms(0).unwrap().remove(0);
    assert_eq!(m.chromatogram(&c).unwrap().1, vec![3.0, 4.0]);
    assert_eq!(m.chromatogram_unit(&c).unwrap(), "mAU");
    let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3.0, 4.0], "mAU"));
    // of another program the numbers and the empty name stay
    let mut m = mz(file("MS:1000799", THERMO, COUNTS, "", &chroms));
    let c = m.chromatograms(0).unwrap().remove(0);
    let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3000.0, 4000.0], ""));
}

const MICROLITRE_PER_MINUTE: &str = "UO:0000271";
const AGILENT: &str = "MS:1001509";
const SCIEX: &str = "MS:1000562";

#[test]
fn the_uv_counts_of_a_masshunter_run_through_msconvert_are_mau() {
    for (software, format, unknown) in [
        (PWIZ, AGILENT, false),
        (PWIZ, SCIEX, true),
        ("MS:1000799", AGILENT, true),
    ] {
        let mut m = mz(file(software, format, COUNTS, "", &[]));
        let list = listed(&mut m);
        assert_eq!(
            m.uv_counts(&list[0]).unwrap(),
            unknown,
            "{software} {format}"
        );
    }
}

#[test]
fn the_pump_flow_of_msconvert_is_ml_per_minute_again() {
    let flow = [trace(
        "QuatPump1 B: Flow",
        "MS:1003020",
        (MICROLITRE_PER_MINUTE, "microliters per minute"),
    )];
    let mut m = mz(file(PWIZ, AGILENT, COUNTS, "", &flow));
    let c = m.chromatograms(0).unwrap().remove(0);
    assert_eq!(m.chromatogram(&c).unwrap().1, vec![3e9, 4e9]);
    assert_eq!(m.chromatogram_unit(&c).unwrap(), "mL/min");
    // another vendor or writer: as the file says
    for (software, format) in [(PWIZ, WATERS), ("MS:1000799", AGILENT)] {
        let mut m = mz(file(software, format, COUNTS, "", &flow));
        let c = m.chromatograms(0).unwrap().remove(0);
        let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
        assert_eq!(
            (y, unit.as_str()),
            (vec![3000.0, 4000.0], "microliters per minute")
        );
    }
}

#[test]
fn the_twc_of_a_sciex_run_through_msconvert_is_mau() {
    let twc = [trace("TWC", "MS:1000813", (ABSORBANCE, "absorbance unit"))];
    let mut m = mz(file(PWIZ, SCIEX, COUNTS, "", &twc));
    let c = m.chromatograms(0).unwrap().remove(0);
    let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3000.0, 4000.0], "mAU"));
    let mut m = mz(file(PWIZ, WATERS, COUNTS, "", &twc));
    let c = m.chromatograms(0).unwrap().remove(0);
    assert_eq!(m.chromatogram_unit(&c).unwrap(), "absorbance unit");
}

#[test]
fn the_dad_signals_of_a_masshunter_run_through_msconvert_are_mau() {
    let signal = [trace(
        "DAD1 A: Sig=254,4 Ref=off",
        "MS:1000812",
        (ABSORBANCE, "absorbance unit"),
    )];
    let mut m = mz(file(PWIZ, AGILENT, COUNTS, "", &signal));
    let c = m.chromatograms(0).unwrap().remove(0);
    let (_, y, unit) = m.chromatogram_with_unit(&c).unwrap();
    assert_eq!((y, unit.as_str()), (vec![3000.0, 4000.0], "mAU"));
    // SCIEX is only known for its TWC
    let mut m = mz(file(PWIZ, SCIEX, COUNTS, "", &signal));
    let c = m.chromatograms(0).unwrap().remove(0);
    assert_eq!(m.chromatogram_unit(&c).unwrap(), "absorbance unit");
}
