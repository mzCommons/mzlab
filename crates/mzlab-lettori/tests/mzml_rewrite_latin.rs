//! `mzml_rewrite`: a Latin-1 byte in a comment or an instruction, which `Mend` passes as it is. Every number is invented.
#![cfg(any(feature = "mzpeak-write", feature = "tutte"))]
#![allow(clippy::unwrap_used)]

use mzlab_lettori::mzml_rewrite::write;

const FILE: &str = r#"<?xml version="1.0" encoding="ISO-8859-1"?>
<!-- préface -->
<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><?note é ?><run id="r"><!-- après --><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="0"><!-- dedans é --></spectrum></spectrumList></run></mzML>
"#;

#[test]
fn a_latin_comment_or_instruction_is_written_as_utf8() {
    // one byte for each character, as a Latin-1 writer leaves them
    let xml: Vec<u8> = FILE.chars().map(|c| u8::try_from(c).unwrap()).collect();
    let mut out = Vec::new();
    let s = write(&mut xml.clone(), xml.len() as u64, &mut out, &mut |_| {}).unwrap();
    assert_eq!((s.spectra, s.lost, s.cut), (1, 0, false));
    let out = String::from_utf8(out).unwrap();
    for text in ["<!-- préface -->", "<!-- après -->", "<!-- dedans é -->"] {
        assert!(out.contains(text), "{text}");
    }
}
