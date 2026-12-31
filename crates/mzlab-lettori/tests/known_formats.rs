//! `known-formats.json` (tools/known_formats.py) and the readers name the same verified versions: one learned on one side only fails here.
//! A TDF schema newer than the list is read and said (`meta.versionGuessed`). Synthetic folder, no lab data.
#![cfg(feature = "tutte")]

use mzlab_core::json::{parse, Value};
use mzlab_core::readers::report::version_in;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common;
mod common_sqlite;
use common_sqlite::pasef;

/// The values of `mark` in `format` whose state is `known`, sorted as text.
fn known(format: &str, mark: &str) -> Vec<String> {
    let doc = parse(include_bytes!("../../mzlab-core/data/known-formats.json")).unwrap();
    let text = |v: &Value, k: &str| v.get(k).and_then(|x| x.str()).unwrap_or("").to_string();
    let Some(Value::Arr(formats)) = doc.get("formats") else {
        panic!("no formats");
    };
    let f = formats.iter().find(|f| text(f, "id") == format).unwrap();
    let Some(Value::Arr(marks)) = f.get("marks") else {
        panic!("no marks in {format}");
    };
    let mut out: Vec<String> = marks
        .iter()
        .filter(|m| text(m, "mark") == mark && text(m, "state") == "known")
        .map(|m| text(m, "value"))
        .collect();
    out.sort();
    assert!(!out.is_empty(), "{format}: {mark}");
    out
}

#[test]
fn the_list_and_the_thermo_reader_verify_the_same_versions() {
    let own = opentfraw::robust::VERIFIED_AS.iter().map(|v| v.0);
    let all = opentfraw::robust::VERIFIED_VERSIONS.iter().copied();
    let mut code: Vec<String> = all.chain(own).map(|v| v.to_string()).collect();
    code.sort();
    assert_eq!(code, known("thermo-raw", "version"));
}

#[test]
fn the_list_and_the_sciex_reader_verify_the_same_block_versions() {
    let code: Vec<String> = (1..=mzlab_core::wiff::scan::VERIFIED_MAX)
        .map(|v| v.to_string())
        .collect();
    assert_eq!(code, known("sciex-wiff", "scan block version"));
}

#[test]
fn the_newest_bruker_schema_of_the_list_is_the_one_of_the_reader() {
    let pair = |v: &String| {
        let (a, b) = v.split_once('.').unwrap();
        (a.parse::<u32>().unwrap(), b.parse::<u32>().unwrap())
    };
    let newest = known("bruker-tdf", "schema").iter().map(pair).max();
    assert_eq!(newest, Some(mzlab_lettori::bruker::guess::NEWEST_SCHEMA));
}

fn open(files: Vec<(&str, Vec<u8>)>) -> Box<dyn Reader> {
    let member = |(name, data): (&str, Vec<u8>)| Member {
        name: name.into(),
        dim: data.len() as u64,
        data: Box::new(data),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
}

fn method(major: &'static str, minor: &'static str) -> (usize, String) {
    let extra = [("SchemaVersionMajor", major), ("SchemaVersionMinor", minor)];
    let (tdf, bin) = pasef::folder_with(1, 20, 10, &extra);
    let mut l = open(vec![
        ("x.d/analysis.tdf", tdf),
        ("x.d/analysis.tdf_bin", bin),
    ]);
    (l.samples()[0].scansioni, l.method(0).unwrap())
}

#[test]
fn a_newer_schema_is_read_and_said_and_a_known_one_is_not() {
    let (scans, known) = method("3", "8");
    assert!(!known.contains("meta.versionGuessed"), "{known}");
    for (major, minor) in [("3", "9"), ("4", "0")] {
        let (n, doc) = method(major, minor);
        assert_eq!(n, scans);
        assert!(
            doc.contains("meta.versionGuessed") && doc.contains(&format!("schema {major}.{minor}")),
            "{doc}"
        );
        assert_named(&doc, "bruker-tdf", "schema", &format!("{major}.{minor}"));
    }
}

/// The guess in the method document `doc` names a format and a mark of the list, and was read as a value the list knows.
fn assert_named(doc: &str, format: &str, mark: &str, found: &str) {
    let doc = parse(doc.as_bytes()).unwrap();
    let v = version_in(doc.get("warnings").unwrap().arr()).unwrap();
    assert_eq!((v.format, v.mark, v.found), (format, mark, found));
    assert!(!v.verified);
    let known = known(format, mark);
    assert!(
        known.iter().any(|k| k == v.read_as),
        "{} {known:?}",
        v.read_as
    );
    assert!(!known.iter().any(|k| k == found), "{found} is known");
}

#[test]
fn an_unknown_compression_is_named_as_the_list_names_it() {
    let (tdf, bin) = pasef::folder_with(1, 20, 10, &[("TimsCompressionType", "3")]);
    let mut l = open(vec![
        ("x.d/analysis.tdf", tdf),
        ("x.d/analysis.tdf_bin", bin),
    ]);
    assert_named(&l.method(0).unwrap(), "bruker-tdf", "compression", "3");
    let losses = l.losses(0).unwrap();
    let report = mzlab_core::readers::report::of_reader(&mut *l, 0, &losses);
    let report = parse(report.as_bytes()).unwrap();
    let version = report.get("version").unwrap();
    assert_eq!(version.get("found").and_then(|v| v.str()), Some("3"));
}

#[test]
fn an_unverified_thermo_version_is_named_as_the_list_names_it() {
    let mut raw = common::thermo::Raw::tsq(57, 60);
    raw.declared_version = 58;
    let mut l = open(vec![("x.raw", raw.bytes())]);
    assert_named(&l.method(0).unwrap(), "thermo-raw", "version", "58");
}

#[test]
fn the_list_and_the_waters_reader_verify_the_same_header_version() {
    let code = vec![mzlab_lettori::waters::VERIFIED_HEADER.to_string()];
    assert_eq!(code, known("waters-raw", "_HEADER.TXT version"));
}
