//! `known-formats.json` (tools/known_formats.py) and the readers name the same verified versions: one learned on one side only fails here.
//! A TDF schema newer than the list is read and said (`meta.versionGuessed`). Synthetic folder, no lab data.
#![cfg(feature = "tutte")]

use mzlab_core::json::{parse, Value};
use mzlab_core::readers::{FileSet, Limits, Member};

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

fn method(major: &'static str, minor: &'static str) -> (usize, String) {
    let extra = [("SchemaVersionMajor", major), ("SchemaVersionMinor", minor)];
    let (tdf, bin) = pasef::folder_with(1, 20, 10, &extra);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)];
    let mut l = mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap();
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
    }
}
