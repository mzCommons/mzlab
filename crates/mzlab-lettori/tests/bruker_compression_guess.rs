//! A `TimsCompressionType` this program does not know: the known layouts try the first frames at opening; one that decodes is used and said in
//! `method/1.warnings` (`meta.versionGuessed`), none gives a precise error at opening, not at the first frame of the conversion. Synthetic folder, no lab data.
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member};

mod common_sqlite;
use common_sqlite::pasef;

fn set(tdf: Vec<u8>, bin: Vec<u8>) -> FileSet {
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)],
    }
}

fn mzml(fs: FileSet) -> String {
    let mut l = mzlab_lettori::open(fs, &Limits::desktop()).unwrap();
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn an_unknown_value_with_a_readable_layout_is_read_and_said() {
    let (tdf, bin) = pasef::folder(1, 200, 100);
    let reference = mzml(set(tdf, bin));
    for value in ["3", "zstd"] {
        let (tdf, bin) = pasef::folder_with(1, 200, 100, &[("TimsCompressionType", value)]);
        let mut l = mzlab_lettori::open(set(tdf.clone(), bin.clone()), &Limits::desktop()).unwrap();
        let doc = l.method(0).unwrap();
        assert!(
            doc.contains("meta.versionGuessed")
                && doc.contains(&format!("TimsCompressionType {value} is not known"))
                && doc.contains("compression 2 layout"),
            "{value}: {doc}"
        );
        // how the database is made, for the user who wants to share it: tables and columns, no value
        assert!(
            doc.contains("\"head\":\"") && doc.contains("Frames: Id, "),
            "{doc}"
        );
        // the spectra are those of the declared codec 2
        let got = mzml(set(tdf, bin));
        let spectra = |x: &str| {
            x[x.find("<spectrumList").unwrap()..x.find("</spectrumList>").unwrap()].to_string()
        };
        assert_eq!(spectra(&got), spectra(&reference), "{value}");
    }
}

#[test]
fn a_known_value_has_no_note() {
    let (tdf, bin) = pasef::folder(1, 20, 10);
    let mut l = mzlab_lettori::open(set(tdf, bin), &Limits::desktop()).unwrap();
    assert!(!l.method(0).unwrap().contains("meta.versionGuessed"));
}

#[test]
fn an_unknown_value_with_no_readable_layout_is_refused_at_opening() {
    let (tdf, mut bin) = pasef::folder_with(1, 200, 100, &[("TimsCompressionType", "3")]);
    // every byte after the 8-byte head of each block is noise: no layout decodes it
    for x in bin.iter_mut().skip(8) {
        *x = 0x5a;
    }
    let e = mzlab_lettori::open(set(tdf, bin), &Limits::desktop())
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");
    let detail = e
        .params
        .iter()
        .find(|p| p.0 == "detail")
        .map(|p| p.1.clone())
        .unwrap();
    assert!(
        detail.contains("TimsCompressionType 3 is not known"),
        "{detail}"
    );
}
