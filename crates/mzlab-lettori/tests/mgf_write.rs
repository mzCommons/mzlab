//! `mgf_write`: the MS/MS spectra of an mzML as MGF, the lines of `msconvert --mgf` plus SCANS and IONMODE. Every number is invented.
#![cfg(any(feature = "mzpeak-write", feature = "tutte"))]

use mzlab_lettori::mgf_write::{write, Summary};

/// `<cvParam>` with a value and, when `unit` is not empty, a unit.
fn cv(acc: &str, value: &str, unit: &str) -> String {
    let unit = match unit {
        "" => String::new(),
        u => format!(r#" unitAccession="{u}""#),
    };
    format!(r#"<cvParam accession="{acc}" name="n" value="{value}"{unit}/>"#)
}

/// A spectrum of two 32-bit peaks (100 -> 10, 200 -> 20.5).
fn spectrum(scan: u32, head: &str, ion: &str) -> String {
    let array = |kind: &str, text: &str| {
        let float = cv("MS:1000521", "", "");
        let plain = cv("MS:1000576", "", "");
        let kind = cv(kind, "", "");
        format!("<binaryDataArray>{float}{plain}{kind}<binary>{text}</binary></binaryDataArray>")
    };
    let precursor = match ion {
        "" => String::new(),
        ion => format!(
            "<precursorList><precursor><selectedIonList><selectedIon>{ion}</selectedIon></selectedIonList></precursor></precursorList>"
        ),
    };
    format!(
        r#"<spectrum id="controllerType=0 scan={scan}" defaultArrayLength="2">{head}{precursor}<binaryDataArrayList>{}{}</binaryDataArrayList></spectrum>"#,
        array("MS:1000514", "AADIQgAASEM="),
        array("MS:1000515", "AAAgQQAApEE=")
    )
}

fn mzml(spectra: &str) -> Vec<u8> {
    format!(
        r#"<?xml version="1.0"?><mzML><referenceableParamGroupList><referenceableParamGroup id="ms2">{}{}</referenceableParamGroup></referenceableParamGroupList><run id="r"><spectrumList>{spectra}</spectrumList></run></mzML>"#,
        cv("MS:1000511", "2", ""),
        cv("MS:1000129", "", "")
    )
    .into_bytes()
}

fn mgf(xml: Vec<u8>) -> (String, Result<Summary, String>) {
    let (size, mut out) = (xml.len() as u64, Vec::new());
    let mut src = xml;
    let sum = write(&mut src, size, &mut out, &mut |_| {}).map_err(|e| e.to_string());
    (String::from_utf8(out).unwrap(), sum)
}

#[test]
fn the_block_of_each_msms_spectrum() {
    let time = format!(
        "<scanList><scan>{}</scan></scanList>",
        cv("MS:1000016", "0.5", "UO:0000031")
    );
    let ms1 = spectrum(1, &cv("MS:1000511", "1", ""), "");
    let positive = format!(
        "{}{}{}{time}",
        cv("MS:1000511", "2", ""),
        cv("MS:1000130", "", ""),
        cv("MS:1000796", "a &amp; b", "")
    );
    let ion = format!(
        "{}{}{}",
        cv("MS:1000744", "300.25", ""),
        cv("MS:1000042", "1.5e3", ""),
        cv("MS:1000041", "2", "")
    );
    let two = spectrum(2, &positive, &ion);
    // negative, from a shared parameter group, with two possible charges
    let ion = format!(
        "{}{}{}",
        cv("MS:1000744", "400.5", ""),
        cv("MS:1000633", "2", ""),
        cv("MS:1000633", "3", "")
    );
    let three = spectrum(3, r#"<referenceableParamGroupRef ref="ms2"/>"#, &ion);
    let none = spectrum(4, &cv("MS:1000511", "2", ""), "");
    let (text, sum) = mgf(mzml(&[ms1, two, three, none].concat()));
    let sum = sum.unwrap();
    assert_eq!(
        (sum.spectra, sum.skipped, sum.points, sum.bytes),
        (2, 1, 4, text.len() as u64)
    );
    assert_eq!(
        text,
        "BEGIN IONS\nTITLE=a & b\nSCANS=2\nRTINSECONDS=30\nPEPMASS=300.25 1500\nCHARGE=2+\nIONMODE=Positive\n100 10\n200 20.5\nEND IONS\n\
BEGIN IONS\nTITLE=controllerType=0 scan=3\nSCANS=3\nPEPMASS=400.5\nCHARGE=2- and 3-\nIONMODE=Negative\n100 10\n200 20.5\nEND IONS\n"
    );
}

#[test]
fn a_run_without_msms_is_an_error() {
    let ms1 = spectrum(1, &cv("MS:1000511", "1", ""), "");
    let (text, sum) = mgf(mzml(&ms1));
    assert!(text.is_empty());
    assert!(sum.unwrap_err().contains("err.file.mgfNoMsms"));
}
