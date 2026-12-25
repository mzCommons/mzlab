#![cfg(feature = "tutte")]
//! A binary file copied in text mode (a CR in front of every LF) reads as its original and says so; an open format with the name of a vendor file, or a Bruker data file alone,
//! opens as what it is.
mod common;
mod common_baf;
mod common_yep;

use common::{andi, mzxml, shimadzu};
use mzlab_core::readers::{Limits, Reader};

fn text_mode(b: &[u8]) -> Vec<u8> {
    let crs =
        |&x: &u8| [b"\r\n".as_slice(), std::slice::from_ref(&x)][usize::from(x != b'\n')].to_vec();
    b.iter().flat_map(crs).collect()
}

fn read(name: &str, b: Vec<u8>) -> mzlab_core::error::Result<Box<dyn Reader>> {
    mzlab_lettori::open(common::file_set(name, b), &Limits::sito())
}

fn all(l: &mut dyn Reader) -> Vec<String> {
    let n = l.index(0).unwrap().len();
    let mut out = vec![format!("{:?}", l.index(0).unwrap())];
    for k in 0..n {
        let s = l.scan(0, k).unwrap();
        out.push(format!("{:?} {:?}", s.mz, s.intensity));
    }
    out
}

/// A run with line feeds of every kind in it: alone, after a CR, two in a row.
fn run() -> Vec<u8> {
    let mut b = shimadzu::qgd(40);
    b.extend(b"\n\n\r\n\r\r\n\0\n".repeat(20_000));
    b
}

#[test]
fn a_copy_in_text_mode_reads_as_its_original() {
    let whole = run();
    let copy = text_mode(&whole);
    assert!(copy.len() > whole.len() + 60_000);
    let (mut a, mut b) = (
        read("run.qgd", whole).unwrap(),
        read("run.qgd", copy).unwrap(),
    );
    assert_eq!(all(&mut *a), all(&mut *b));
    assert!(!a.method(0).unwrap().contains("meta.textCopy"));
    let doc = b.method(0).unwrap();
    assert!(
        doc.contains(r#"{"key":"meta.textCopy","place":"run.qgd"}"#),
        "{doc}"
    );
    let l = b.losses(0).unwrap();
    assert!(!l.partial() && l.shown_cause() == mzlab_core::readers::TEXT_COPY);
    let head = b.mzml_header(0).unwrap().unwrap();
    assert!(head
        .run_params
        .iter()
        .any(|p| p.1.contains("meta.textCopy")));
}

#[test]
fn a_line_feed_without_its_cr_leaves_the_file_as_it_is() {
    let mut copy = text_mode(&run());
    copy.push(b'\n');
    assert!(read("run.qgd", copy).is_err());
}

/// A plain mzML, which the page and the app read with the engine.
fn mzml() -> Vec<u8> {
    let mut l = read("run.mzXML", mzxml::mzxml(&mzxml::run(), mzxml::FLAT)).unwrap();
    common::written_mzml(&mut l)
}

#[test]
fn an_open_format_with_the_name_of_a_vendor_file_opens_as_what_it_is() {
    let xml = mzxml::mzxml(&mzxml::run(), mzxml::FLAT);
    let cdf = andi::andi_ms(&andi::FLAT_RUN);
    for (right, b) in [
        ("run.mzXML", xml),
        ("run.CDF", cdf),
        ("run.xml", mzml()), // the name an mzML of this crate alone goes by
    ] {
        let mut a = read(right, b.clone()).unwrap();
        let (points, written) = (all(&mut *a), common::written_mzml(&mut a));
        assert!(points.len() > 1);
        for name in ["run.raw", "run.lcd", "run.d", "run"] {
            let mut l = read(name, b.clone()).unwrap_or_else(|e| panic!("{right} {name}: {e:?}"));
            assert_eq!(all(&mut *l), points, "{right} as {name}");
            let m = common::written_mzml(&mut l);
            assert!(m == written || right == "run.xml", "{right} as {name}");
        }
    }
}

#[test]
fn a_file_of_no_open_format_keeps_its_refusal() {
    for (name, b, key) in [
        (
            "run.raw",
            b"<?xml version=\"1.0\"?><other/>".to_vec(),
            "err.file.notThisFormat",
        ),
        ("run.raw", Vec::new(), "err.file.empty"),
        ("run", b"\0\0\0\0".to_vec(), "err.file.notAccepted"),
    ] {
        let e = read(name, b).err().unwrap();
        assert_eq!(e.key, key, "{name}");
        assert!(e.params.iter().any(|p| p.1 == name), "{:?}", e.params);
    }
}

#[test]
fn the_data_file_of_a_bruker_run_opens_alone_with_the_name_of_its_sample() {
    let yep = common_yep::file(&common_yep::run());
    let baf = common_baf::every_kind().bytes();
    for (own, given, b) in [
        ("S1.d/analysis.yep", "S1.yep", yep),
        ("S1.d/analysis.baf", "S1.BAF", baf),
    ] {
        let mut a = read(own, b.clone()).unwrap();
        let mut l = read(given, b.clone()).unwrap_or_else(|e| panic!("{given}: {e:?}"));
        assert!(all(&mut *a).len() > 1);
        assert_eq!(all(&mut *l), all(&mut *a), "{given}");
        assert!(
            common::written_mzml(&mut l) == common::written_mzml(&mut a),
            "{given}"
        );
        // the extension alone is not enough: the bytes of another file keep the refusal
        let e = read(given, vec![0; b.len()]).err().unwrap();
        assert_eq!(e.key, "err.file.notAccepted", "{given}");
    }
}
