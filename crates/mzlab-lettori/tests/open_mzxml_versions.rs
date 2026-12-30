//! mzXML across its schema generations (1.x to 3.x and newer), with invented values: the root of 1.x, what says a profile, the stated TIC, the FAIMS
//! voltage, a filtered export and the version warning.

mod common;

use base64::Engine;
use common::file_set;
use mzlab_core::readers::{Limits, Reader};

fn peaks(pairs: &[(f32, f32)]) -> String {
    let b: Vec<u8> = pairs
        .iter()
        .flat_map(|&(x, y)| [x.to_be_bytes(), y.to_be_bytes()].concat())
        .collect();
    let text = base64::engine::general_purpose::STANDARD.encode(b);
    format!("<peaks precision=\"32\" byteOrder=\"network\" pairOrder=\"m/z-int\">{text}</peaks>")
}

fn scan(num: u32, attrs: &str, pairs: &[(f32, f32)]) -> String {
    let n = pairs.len();
    format!(
        "<scan num=\"{num}\" msLevel=\"1\" peaksCount=\"{n}\" retentionTime=\"PT{num}S\" {attrs}>{}</scan>\n",
        peaks(pairs)
    )
}

const PEAKS: [(f32, f32); 3] = [(100.5, 10.0), (101.5, 20.0), (102.5, 5.0)];
const PROFILE: [(f32, f32); 3] = [(100.5, 0.0), (101.5, 20.0), (102.5, 0.0)];

fn v3(namespace: &str, head: &str, scans: &str) -> Vec<u8> {
    format!("<mzXML xmlns=\"http://sashimi.sourceforge.net/schema_revision/{namespace}\"><msRun scanCount=\"1\">{head}{scans}</msRun></mzXML>\n")
        .into_bytes()
}

fn open(byte: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(file_set("campione.mzXML", byte), &Limits::sito()).unwrap()
}

#[test]
fn a_1x_file_with_msrun_as_its_root_opens() {
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<msRun xmlns=\"http://sashimi.sourceforge.net/schema/\" scanCount=\"2\">\n\
         <instrument manufacturer=\"Maker\" model=\"Trap\" ionisation=\"ESI\" msType=\"Ion Trap\"/>\n{}{}</msRun>\n",
        scan(1, "centroided=\"1\"", &PEAKS),
        scan(2, "centroided=\"1\"", &PEAKS)
    );
    let mut r = open(text.into_bytes());
    assert_eq!(r.index(0).unwrap().len(), 2);
    assert_eq!(r.missing(0), 0);
    assert_eq!(r.losses(0).unwrap().cause, "");
    assert_eq!(r.scan(0, 1).unwrap().mz, [100.5, 101.5, 102.5]);
    let doc = r.method(0).unwrap();
    assert!(doc.contains("\"manufacturer\":\"Maker\"") && doc.contains("\"model\":\"Trap\""));
}

#[test]
fn an_msrun_of_another_namespace_is_not_an_mzxml() {
    let text = format!("<msRun>{}</msRun>", scan(1, "", &PEAKS));
    let found = mzlab_lettori::open(file_set("x.mzXML", text.into_bytes()), &Limits::sito());
    assert!(found.is_err());
}

#[test]
fn the_collision_energy_of_1x_is_on_the_precursor() {
    let body = scan(1, "", &PEAKS).replace(
        "<peaks",
        "<precursorMz precursorIntensity=\"5\" collisionEnergy=\"35\">400.5</precursorMz><peaks",
    );
    let mut r = open(v3("mzXML_2.0", "", &body));
    let s = r.scan(0, 0).unwrap();
    let e = r.extra_mzml(&s);
    assert_eq!(e.precursors[0].energy, Some(("MS:1000045".into(), 35.0)));
}

#[test]
fn what_says_a_profile() {
    let profile = |head: &str, attrs: &str, pairs: &[(f32, f32)]| {
        let mut r = open(v3("mzXML_3.2", head, &scan(1, attrs, pairs)));
        r.scan(0, 0).unwrap().profile
    };
    let done = "<dataProcessing centroided=\"1\"/><dataProcessing/>";
    assert!(!profile("", "centroided=\"1\"", &PROFILE));
    assert!(profile(done, "centroided=\"0\"", &PEAKS));
    assert!(!profile(done, "", &PROFILE));
    assert!(profile("", "filterLine=\"FTMS + p NSI Full ms\"", &PEAKS));
    assert!(!profile(
        "",
        "filterLine=\"ITMS - c NSI Full ms\"",
        &PROFILE
    ));
    assert!(profile("", "", &PROFILE));
    assert!(!profile("", "", &PEAKS));
}

#[test]
fn the_stated_tic_and_faims_voltage_reach_the_mzml() {
    let attrs = "totIonCurrent=\"1000\" compensationVoltage=\"-45\"";
    let mut r = open(v3("mzXML_3.2", "", &scan(1, attrs, &PEAKS)));
    let s = r.scan(0, 0).unwrap();
    let e = r.extra_mzml(&s);
    assert_eq!(e.tic, Some(1000.0));
    assert_eq!(e.scan_params[0].accession, "MS:1001581");
    assert_eq!(e.scan_params[0].value, "-45");
}

#[test]
fn a_whole_filtered_export_is_not_a_cut_copy() {
    let head = "<mzXML><msRun scanCount=\"500\">";
    let one = scan(1, "", &PEAKS);
    let index = format!(
        "<index name=\"scan\"><offset id=\"1\">{}</offset></index>",
        head.len()
    );
    let mut r = open(format!("{head}{one}</msRun>{index}</mzXML>\n").into_bytes());
    assert_eq!(r.missing(0), 0);
    assert_eq!(r.losses(0).unwrap().cause, "");
    // nor does a run that never closes, when the index matches its scans
    let mut r = open(format!("{head}{one}{index}</mzXML>\n").into_bytes());
    assert_eq!(r.missing(0), 0);
    // without the index nothing says the other scans were left out on purpose
    let mut r = open(format!("{head}{one}</msRun></mzXML>\n").into_bytes());
    assert_eq!(r.missing(0), 499);
}

#[test]
fn a_newer_schema_is_read_and_said() {
    let mut r = open(v3("mzXML_4.0", "", &scan(1, "", &PEAKS)));
    assert_eq!(r.scan(0, 0).unwrap().mz.len(), 3);
    let doc = r.method(0).unwrap();
    assert!(doc.contains("meta.versionGuessed") && doc.contains("4.0"));
    let mut r = open(v3("mzXML_3.2", "", &scan(1, "", &PEAKS)));
    assert!(!r.method(0).unwrap().contains("meta.versionGuessed"));
}

#[test]
fn accents_of_an_iso_8859_1_header_are_kept() {
    let mut b = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><mzXML><msRun><msInstrument><msModel category=\"msModel\" value=\"Mod\xe8le\"/></msInstrument>".to_vec();
    b.extend(scan(1, "", &PEAKS).into_bytes());
    b.extend(b"</msRun></mzXML>");
    assert!(open(b).method(0).unwrap().contains("Modèle"));
}
