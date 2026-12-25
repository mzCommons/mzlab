#![cfg(feature = "tutte")]
//! A binary file copied in text mode (a CR in front of every LF) reads as its original and says so; an open format with the name of a vendor file is named for what it is.
mod common;

use common::shimadzu;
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

#[test]
fn an_open_format_with_the_name_of_a_vendor_file_is_named() {
    let xml =
        |root: &str| format!("<?xml version=\"1.0\"?>\n<{root} version=\"1\">\n").into_bytes();
    for (name, root, kind) in [
        ("run.raw", "mzXML xmlns=\"x\"", "mzXML"),
        ("run.raw", "indexedmzML", "mzML"),
        ("run.lcd", "mzML", "mzML"),
    ] {
        let e = read(name, xml(root)).err().unwrap();
        assert_eq!(e.key, "err.file.renamed", "{name} {root}");
        assert!(
            e.params.contains(&("kind", kind.to_string())),
            "{:?}",
            e.params
        );
    }
    let e = read("run.raw", b"CDF\x01\0\0\0\0".to_vec()).err().unwrap();
    assert!(
        e.key == "err.file.renamed" && e.params.contains(&("kind", "CDF".into())),
        "{e:?}"
    );
    let e = read("run.raw", b"<?xml version=\"1.0\"?><other/>".to_vec())
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.notThisFormat");
}
