//! Every mzML is written in ASCII, so that character offsets and byte offsets are the same, and its texts read back unchanged.
use super::*;
use crate::method::xml_unescape;
use crate::mzml::Spectrum;

const TEXT: &str = "5 µL at 40 °C, città <a&b> 𝛼";

fn written() -> Vec<u8> {
    let h = Header {
        software: ("mzLab".into(), "1".into()),
        run: "run".into(),
        sample: Some(("s1".into(), TEXT.into())),
        run_params: vec![(crate::method::USERPARAM.into(), TEXT.into())],
        ..Header::default()
    };
    let s = Spectrum {
        id: "scan=1 µ".into(),
        level: 1,
        mz: vec![100.0, 200.0],
        intensity: vec![1.0, 2.0],
        filter: TEXT.into(),
        ..Spectrum::default()
    };
    let mut out = Vec::new();
    let mut w = MzmlWriter::indicizzato(&mut out, &h, Options::default()).unwrap();
    w.open_spectra(1).unwrap();
    w.spectrum(&s).unwrap();
    w.close_spectra().unwrap();
    w.finish().unwrap();
    out
}

#[test]
fn references_stand_for_every_character_outside_ascii() {
    assert_eq!(ascii_refs("plain &amp;"), "plain &amp;");
    assert_eq!(ascii_refs("µ𝛼"), "&#xB5;&#x1D6FC;");
    assert_eq!(xml_unescape(&ascii_refs(&esc(TEXT))), TEXT);
}

#[test]
fn an_mzml_with_such_texts_is_ascii_and_reads_back() {
    let out = written();
    assert!(out.is_ascii());
    let text = String::from_utf8(out).unwrap();
    assert_eq!(crate::method::from_userparam(&text).as_deref(), Some(TEXT));
    // the offsets of the index are those of the bytes written
    let at = text
        .split("<offset idRef=\"scan=1 &#xB5;\">")
        .nth(1)
        .unwrap();
    let at: usize = at.split('<').next().unwrap().parse().unwrap();
    assert!(text[at..].starts_with("<spectrum "));
}

#[test]
fn a_level_the_file_does_not_say_is_not_read_as_ms1() {
    let s = Spectrum {
        id: "scan=1".into(),
        level: 0,
        mz: vec![100.0],
        intensity: vec![1.0],
        ..Spectrum::default()
    };
    let mut out = Vec::new();
    let mut w = MzmlWriter::new(&mut out, &Header::default()).unwrap();
    w.open_spectra(1).unwrap();
    w.spectrum(&s).unwrap();
    w.close_spectra().unwrap();
    w.finish().unwrap();
    let back = crate::mzml::read(&out[..]).unwrap();
    assert_eq!(back.spectra[0].level, 0);
}
