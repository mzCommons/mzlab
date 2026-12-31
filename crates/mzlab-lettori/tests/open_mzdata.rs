//! The module `aperti` reads an mzData 1.05 file and an mzML draft named `.xml` (docs/agenti/readers-open.md). The files are built here; the official PSI samples are
//! checked by `tests/test_mzml_official_wasm.py`.
#![cfg(feature = "mzxml")]

mod common;

use base64::Engine;
use common::{file_set, written_mzml};
use mzlab_core::readers::Limits;

fn b64(v: &[f64], big: bool, wide: bool) -> String {
    let bytes: Vec<u8> = v
        .iter()
        .flat_map(|&x| match (big, wide) {
            (true, true) => x.to_be_bytes().to_vec(),
            (false, true) => x.to_le_bytes().to_vec(),
            (true, false) => (x as f32).to_be_bytes().to_vec(),
            (false, false) => (x as f32).to_le_bytes().to_vec(),
        })
        .collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn arrays(mz: &[f64], it: &[f64], big: bool, wide: bool) -> String {
    let (p, e) = (
        if wide { 64 } else { 32 },
        if big { "big" } else { "little" },
    );
    format!(
        r#"<mzArrayBinary><data precision="{p}" endian="{e}" length="{}">{}</data></mzArrayBinary><intenArrayBinary><data precision="{p}" endian="{e}" length="{}">{}</data></intenArrayBinary>"#,
        mz.len(),
        b64(mz, big, wide),
        it.len(),
        b64(it, big, wide)
    )
}

const PREC: &str = r#"<precursorList count="1"><precursor msLevel="1" spectrumRef="1"><ionSelection><cvParam cvLabel="psi" accession="PSI:1000040" name="MassToChargeRatio" value="250.5"/><cvParam cvLabel="psi" accession="PSI:1000041" name="ChargeState" value="2"/></ionSelection><activation><cvParam cvLabel="psi" accession="PSI:1000044" name="Method" value="CID"/><cvParam cvLabel="psi" accession="PSI:1000045" name="CollisionEnergy" value="25"/></activation></precursor></precursorList>"#;

fn spectrum(id: u32, level: u8, minutes: f64, prec: &str, data: &str) -> String {
    format!(
        r#"<spectrum id="{id}"><spectrumDesc><spectrumSettings><acqSpecification spectrumType="discrete" methodOfCombination="sum" count="1"><acquisition acqNumber="{id}"/></acqSpecification><spectrumInstrument msLevel="{level}" mzRangeStart="50" mzRangeStop="500"><cvParam cvLabel="psi" accession="PSI:1000038" name="TimeInMinutes" value="{minutes}"/><cvParam cvLabel="psi" accession="PSI:1000037" name="Polarity" value="Positive"/></spectrumInstrument></spectrumSettings>{prec}</spectrumDesc>{data}</spectrum>"#
    )
}

const MZ: [f64; 3] = [100.25, 200.5, 300.75];
const IT: [f64; 3] = [10.0, 20.0, 30.0];

fn file(big: bool, wide: bool) -> Vec<u8> {
    let s = [
        spectrum(1, 1, 0.1, "", &arrays(&MZ, &IT, big, wide)),
        spectrum(2, 2, 0.2, PREC, &arrays(&MZ[..2], &IT[..2], big, wide)),
    ]
    .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><mzData version="1.05"><description><admin><sampleName>S &amp; one</sampleName></admin><instrument><instrumentName>Synth Q</instrumentName></instrument><dataProcessing><software><name>synth</name><version>1.0</version></software></dataProcessing></description><spectrumList count="2">{s}</spectrumList></mzData>"#
    )
    .into_bytes()
}

fn open(name: &str, b: Vec<u8>) -> mzlab_core::error::Result<Box<dyn mzlab_core::readers::Reader>> {
    mzlab_lettori::open(file_set(name, b), &Limits::sito())
}

#[test]
fn every_precision_and_byte_order_reads_the_same_values() {
    for big in [false, true] {
        for wide in [false, true] {
            let mut l = open("tiny.mzData1.05.xml", file(big, wide)).unwrap();
            assert_eq!(l.samples()[0].scansioni, 2);
            let s = l.scan(0, 0).unwrap();
            assert_eq!(s.mz, MZ, "big={big} wide={wide}");
            assert_eq!(s.intensity, [10.0f32, 20.0, 30.0]);
            assert_eq!((s.level, s.polarity, s.id.as_str()), (1, 1, "scan=1"));
            assert!((s.rt - 0.1).abs() < 1e-12);
            let t = l.scan(0, 1).unwrap();
            assert_eq!((t.level, t.precursor), (2, Some(250.5)));
        }
    }
}

#[test]
fn the_name_does_not_matter_the_content_does() {
    for name in ["a.xml", "a.mzData", "a.mzdata"] {
        assert!(open(name, file(true, false)).is_ok(), "{name}");
    }
    let mut fs = file_set(
        "plain.xml",
        b"<?xml version=\"1.0\"?><note>hello</note>".to_vec(),
    );
    assert_eq!(mzlab_lettori::riconosci(&mut fs).map(|e| e.id), None);
    let err = open("plain.xml", b"<?xml version=\"1.0\"?><note/>".to_vec())
        .err()
        .unwrap();
    assert_eq!(err.key, "err.file.notAccepted");
}

/// MassHunter exports `S1.mzdata.xml`: the run is `S1`, a folder and the desktop take the name, any other `.xml` stays out.
#[test]
fn the_name_masshunter_gives_is_a_run() {
    for name in ["S1.mzdata.xml", "S1.mzData.XML", "S1.mzdata", "S1.xml"] {
        let l = open(name, file(true, false)).unwrap();
        assert_eq!(l.samples()[0].name, "S1", "{name}");
    }
    let known = mzlab_lettori::estensioni();
    assert!(known.contains(&".mzdata.xml") && !known.contains(&".xml"));
}

/// The one-file formats of the registry come out of a `.zip` too (an mzML in another archive is for the command line alone).
#[test]
fn a_zip_keeps_every_format_of_one_file() {
    let readers = mzlab_lettori::registry().into_iter();
    // a text of spectra is taken only from an archive without a run (`peak_list`)
    let one_file = readers.filter(|r| r.id != "mzml-wrapped" && r.id != "peak-text");
    for ext in one_file.flat_map(|r| r.estensioni) {
        if !matches!(*ext, ".d" | ".ms") {
            let name = format!("run/S1{ext}");
            assert!(mzlab_core::zipread::known(&name), "{name}");
        }
    }
    assert!(!mzlab_core::zipread::known("run/method.xml"));
}

#[test]
fn the_mzml_written_has_the_precursor_and_the_sums() {
    let mut l = open("tiny.xml", file(true, true)).unwrap();
    let out = String::from_utf8(written_mzml(&mut l)).unwrap();
    assert!(out.contains(r#"name="charge state" value="2""#));
    assert!(out.contains(r#"name="collision energy" value="25""#));
    assert!(out.contains("Synth Q"));
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.intensity, [60.0]);
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert_eq!(bpc.intensity, [30.0]);
}

#[test]
fn a_cut_copy_keeps_whole_spectra_and_counts_the_rest() {
    let b = file(true, true);
    let cut = &b[..b.len() - 200];
    let mut l = open("cut.xml", cut.to_vec()).unwrap();
    assert_eq!(l.samples()[0].scansioni, 1);
    assert_eq!(l.missing(0), 1);
}

#[test]
fn damaged_arrays_are_errors_with_a_key() {
    let bad_len =
        String::from_utf8(file(true, true))
            .unwrap()
            .replacen(r#"length="3""#, r#"length="4""#, 1);
    let mut l = open("x.xml", bad_len.into_bytes()).unwrap();
    assert_eq!(l.scan(0, 0).err().unwrap().key, "err.file.xml");
    let bad_b64 = String::from_utf8(file(true, true)).unwrap().replacen(
        "<data precision=\"64\" endian=\"big\" length=\"3\">",
        "<data precision=\"64\" endian=\"big\" length=\"3\">!!",
        1,
    );
    let mut l = open("x.xml", bad_b64.into_bytes()).unwrap();
    assert_eq!(l.scan(0, 0).err().unwrap().key, "err.file.base64");
}

#[test]
fn an_mzml_draft_named_xml_reads_like_the_same_file_named_mzml() {
    let (big, it) = (true, IT);
    let arr = |acc: &str, v: &[f64]| {
        format!(
            r#"<binaryDataArray><cvParam accession="MS:1000523"/><cvParam accession="{acc}"/><binary>{}</binary></binaryDataArray>"#,
            b64(v, big, true)
        )
    };
    let x = format!(
        r#"<?xml version="1.0"?><mzML version="0.99.0"><run id="r"><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="3"><cvParam accession="MS:1000511" name="ms level" value="1"/><binaryDataArrayList>{}{}</binaryDataArrayList></spectrum></spectrumList></run></mzML>"#,
        arr("MS:1000514", &MZ),
        arr("MS:1000515", &it)
    )
    .into_bytes();
    let mut a = open("tiny.mzML0.93.xml", x.clone()).unwrap();
    // a plain `.mzML` is read by the engine, not by the registry of this module
    let run = mzlab_core::mzml::read(&x[..]).unwrap();
    let s = a.scan(0, 0).unwrap();
    assert_eq!(s.mz, MZ);
    assert_eq!(
        (s.mz, s.intensity),
        (run.spectra[0].mz.clone(), run.spectra[0].intensity.clone())
    );
}

#[test]
fn arrays_that_cannot_be_read_are_an_error_not_an_empty_spectrum() {
    // the 0.93 draft names the number type in an attribute the reader does not know: the spectrum must not come out with no points
    let x = br#"<?xml version="1.0"?><mzML version="0.93"><run id="r"><spectrumList count="1"><spectrum index="0" id="S1" defaultArrayLength="1"><binaryDataArrayList><binaryDataArray dataType="32-bit float"><cvParam accession="MS:1000514"/><binary>AAAAwA==</binary></binaryDataArray><binaryDataArray dataType="32-bit float"><cvParam accession="MS:1000515"/><binary>AAAAwA==</binary></binaryDataArray></binaryDataArrayList></spectrum></spectrumList></run></mzML>"#;
    let mut l = open("tiny.mzML0.93.xml", x.to_vec()).unwrap();
    assert_eq!(l.scan(0, 0).err().unwrap().key, "err.file.xml");
}

#[test]
fn invalid_metadata_fields_flag_the_spectrum_as_damaged() {
    let base = file(false, true);
    let replace_one = |from: &[u8], to: &[u8]| {
        let pos = base
            .windows(from.len())
            .position(|w| w == from)
            .expect("needle present");
        let mut out = base.clone();
        out.splice(pos..pos + from.len(), to.iter().copied());
        out
    };
    let cases: [(&str, usize, usize, Vec<u8>); 5] = [
        (
            "bad TimeInMinutes",
            0,
            1,
            replace_one(br#"value="0.1""#, br#"value="0.1X""#),
        ),
        (
            "bad msLevel",
            1,
            0,
            replace_one(br#"msLevel="2""#, br#"msLevel="2X""#),
        ),
        (
            "bad precursor m/z",
            1,
            0,
            replace_one(br#"value="250.5""#, br#"value="250.X""#),
        ),
        (
            "control byte before value",
            0,
            1,
            replace_one(br#" value="0.1""#, b"\x16value=\"0.1\""),
        ),
        (
            "invalid utf8 in Method",
            1,
            0,
            replace_one(br#"value="CID""#, b"value=\"CI\xf8\""),
        ),
    ];
    for (label, bad_k, good_k, bytes) in cases {
        let mut l = open("bad.mzData", bytes).expect(label);
        let err = l
            .scan(0, bad_k)
            .err()
            .unwrap_or_else(|| panic!("{label}: expected err.file.xml"));
        assert_eq!(err.key, "err.file.xml", "{label}");
        assert!(
            l.scan(0, good_k).is_ok(),
            "{label}: healthy scan must still read"
        );
        let index = l.index(0).expect(label).to_vec();
        assert_eq!((index[0].livello, index[1].livello), (1, 2), "{label}");
        assert!(index.iter().all(|v| v.rt.is_finite()), "{label}");
        for id in ["TIC", "BPC"] {
            let t = l.chromatogram(0, id).expect(label).time;
            assert!(t.iter().all(|x| x.is_finite()), "{label} {id}: {t:?}");
        }
        let lost = l.losses(0).expect(label);
        assert_eq!((lost.declared, lost.read), (2, 1), "{label}");
    }
}

#[test]
fn a_charge_or_an_energy_with_its_unit_does_not_cost_the_spectrum() {
    let base = String::from_utf8(file(false, true)).unwrap();
    for (from, to) in [
        (
            r#"name="ChargeState" value="2""#,
            r#"name="ChargeState" value="2+""#,
        ),
        (
            r#"name="CollisionEnergy" value="25""#,
            r#"name="CollisionEnergy" value="25 eV""#,
        ),
    ] {
        assert!(base.contains(from));
        let mut l = open("unit.mzData", base.replace(from, to).into_bytes()).unwrap();
        let s = l.scan(0, 1).expect(to);
        assert_eq!((s.level, s.precursor), (2, Some(250.5)), "{to}");
    }
}

/// `TimeInMinutes` is optional: a file without one says so, for the whole run and for each spectrum written; one time in the file is enough not to.
#[test]
fn a_file_that_states_no_time_says_so() {
    let text = String::from_utf8(file(false, true)).unwrap();
    let time = |minutes: &str| {
        format!(
            r#"<cvParam cvLabel="psi" accession="PSI:1000038" name="TimeInMinutes" value="{minutes}"/>"#
        )
    };
    let first = text.replace(&time("0.2"), "");
    let none = first.replace(&time("0.1"), "");
    assert!(first.len() < text.len() && none.len() < first.len());
    for (text, untimed) in [(text, false), (first, false), (none, true)] {
        let mut l = open("tiny.xml", text.into_bytes()).unwrap();
        assert_eq!(l.losses(0).unwrap().no_times, untimed);
        let out = String::from_utf8(written_mzml(&mut l)).unwrap();
        assert_eq!(!out.contains("MS:1000016"), untimed);
    }
}

/// A `<data>` cut inside a value, or not there at all, leaves the spectrum out and counts it: no lost point and no sum of 0 goes unsaid.
#[test]
fn a_damaged_array_costs_its_spectrum_and_is_counted() {
    let good = String::from_utf8(file(false, false)).unwrap();
    let at = good.rfind("<intenArrayBinary>").unwrap() + "<intenArrayBinary>".len();
    let end = at + good[at..].find("</intenArrayBinary>").unwrap();
    let text = at + good[at..].find('>').unwrap() + 1;
    let data_end = at + good[at..].find("</data>").unwrap();
    let raw = base64::engine::general_purpose::STANDARD
        .decode(&good[text..data_end])
        .unwrap();
    let cut = base64::engine::general_purpose::STANDARD.encode(&raw[..raw.len() - 1]);
    let head = good[at..text].replace(" length=\"3\"", "");
    let cut = format!("{}{head}{cut}</data>{}", &good[..at], &good[end..]);
    let none = format!("{}{}", &good[..at], &good[end..]);
    for bytes in [cut, none] {
        let mut l = open("x.xml", bytes.into_bytes()).unwrap();
        let index = l.index(0).unwrap().to_vec();
        assert_eq!(index.len(), 2);
        assert!(l.scan(0, 0).is_ok());
        assert!(l.scan(0, 1).is_err());
        let lost = l.losses(0).unwrap();
        assert_eq!((lost.declared, lost.read), (2, 1));
        assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity, [60.0]);
    }
}
