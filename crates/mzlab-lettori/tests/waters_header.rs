#![cfg(feature = "waters")]
//! A `_HEADER.TXT` whose calibration line is broken (cut inside a number with the line end kept, or overwritten with zero bytes) counts as one without
//! it, and zero bytes make it the header of a calibrated run. Synthetic `folder_file`.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

fn method(header: Vec<u8>) -> String {
    let mut f = folder_file();
    f.iter_mut().find(|x| x.0 == "_HEADER.TXT").unwrap().1 = header;
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    l.method(0).unwrap()
}

#[test]
fn a_calibration_line_that_cannot_be_read_is_told() {
    let header = folder_file()
        .into_iter()
        .find(|x| x.0 == "_HEADER.TXT")
        .unwrap()
        .1;
    let lost = "function 1: no calibration line in _HEADER.TXT";
    assert!(!method(header.clone()).contains(lost));
    let at = header.windows(6).position(|w| w == b"$$ Cal").unwrap();
    let value = at + b"$$ Cal Function 1: ".len();
    let mut cut = header[..value + 3].to_vec();
    cut.extend_from_slice(b"\r\n");
    let mut holes = header.clone();
    holes[value + 1..value + 4].fill(0);
    // zero bytes over every calibration line and what follows it, the last line end kept
    let mut wiped = header.clone();
    wiped[at..header.len() - 2].fill(0);
    // the first coefficient alone, the lines after it whole
    let text = String::from_utf8(header).unwrap();
    let first = text.replace("Cal Function 1: 0,1,T1", "Cal Function 1: -0.5");
    assert_ne!(first, text);
    let first = first.into_bytes();
    for (name, h) in [
        ("cut", cut),
        ("holes", holes),
        ("wiped", wiped),
        ("first", first),
    ] {
        let m = method(h);
        assert!(m.contains(lost), "{name}: {m}");
    }
}
