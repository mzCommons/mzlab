//! `mzlab-cli file convert FOLDER` with a plain mzML in the folder: left aside with a note and an item (never converted, never read twice), the dry run
//! lists the same items as the real run, the `--out` folder is not walked again, and an mzML named as an input is still refused (exit 4).
use std::path::{Path, PathBuf};

use crate::convert_fixtures::{folder, makers};
use crate::convert_tests::convert;
use crate::flow_run_tests::p;

/// `in/` with the synthetic vendor files and one mzML made from one of them.
fn with_mzml(tag: &str) -> (PathBuf, PathBuf) {
    let dir = folder(tag);
    let src = makers(&dir, false);
    let first = dir.join("first");
    assert_eq!(
        convert(&[p(&src.join("a.mzXML")), "--out", p(&first)]).code,
        0
    );
    std::fs::copy(first.join("a.mzML"), src.join("c.mzML")).unwrap();
    (dir, src)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".mzML"))
        .collect();
    v.sort();
    v
}

#[test]
fn a_plain_mzml_in_a_folder_is_left_aside_and_the_rest_is_converted() {
    let (dir, src) = with_mzml("mzml_aside");
    let out = dir.join("out");
    let o = convert(&[p(&src), "--out", p(&out), "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stderr.contains("note: ") && o.stderr.contains("c.mzML"),
        "{}",
        o.stderr
    );
    assert_eq!(names(&out), ["a.mzML", "b.mzML"]);
    let doc = String::from_utf8(o.stdout).unwrap();
    assert!(
        doc.contains("\"skipped\":true,\"reason\":\"already an mzML"),
        "{doc}"
    );
}

#[test]
fn the_dry_run_lists_the_same_items_as_the_real_run() {
    let (dir, src) = with_mzml("mzml_dry");
    let dry = convert(&[p(&src), "--out", p(&dir.join("out")), "--json", "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    let real = convert(&[p(&src), "--out", p(&dir.join("out")), "--json"]);
    let key = |b: &[u8]| String::from_utf8_lossy(b).matches("\"input\":").count();
    assert_eq!(key(&dry.stdout), key(&real.stdout));
    assert!(String::from_utf8_lossy(&dry.stdout).contains("c.mzML\",\"skipped\":true"));
    assert!(dry.stderr.contains("1 mzML left aside"), "{}", dry.stderr);
}

#[test]
fn a_second_run_into_an_out_inside_the_input_converts_nothing_new() {
    let (dir, src) = with_mzml("mzml_inside");
    let out = src.join("out");
    assert_eq!(convert(&[p(&src), "--out", p(&out)]).code, 0);
    let again = convert(&[p(&src), "--out", p(&out), "--json"]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(names(&out), ["a.mzML", "b.mzML"]);
    let doc = String::from_utf8(again.stdout).unwrap();
    assert!(!doc.contains("out/a.mzML\",\"output"), "{doc}");
    assert_eq!(doc.matches("\"input\":").count(), 3, "{doc}");
    drop(dir);
}

#[test]
fn an_mzml_named_as_an_input_is_still_refused() {
    let (dir, src) = with_mzml("mzml_named");
    let o = convert(&[p(&src.join("c.mzML")), "--out", p(&dir.join("out"))]);
    assert_eq!(o.code, 4, "{}", o.stderr);
}

#[test]
fn hidden_names_in_a_folder_are_not_datasets() {
    let dir = folder("hidden_names");
    let src = makers(&dir, false);
    std::fs::write(src.join("._a.mzXML"), "\0\u{5}\u{16}\u{7}Mac OS X").unwrap();
    std::fs::create_dir(src.join("__MACOSX")).unwrap();
    std::fs::write(src.join("__MACOSX/a.mzXML"), "no run").unwrap();
    let out = dir.join("out");
    let o = convert(&[p(&src), "--out", p(&out), "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(names(&out), ["a.mzML", "b.mzML"]);
}

/// Links that go round (`a/up` to the folder above, two folders linked to each other) end: every file is met once.
#[cfg(unix)]
#[test]
fn links_that_go_round_give_every_file_once() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    for n in ["a", "b"] {
        std::fs::create_dir_all(d.path().join(n)).unwrap();
        std::fs::write(d.path().join(n).join(format!("{n}.mzXML")), "x").unwrap();
    }
    symlink("..", d.path().join("a/up")).unwrap();
    symlink("../b", d.path().join("a/other")).unwrap();
    symlink("../a", d.path().join("b/other")).unwrap();
    let (mut out, mut left) = (Vec::new(), Vec::new());
    let known = [".mzxml", ".mzml"];
    super::scan(d.path(), Path::new(""), &known, (&mut out, &mut left)).unwrap();
    let mut names: Vec<_> = out.iter().filter_map(|p| p.file_name()).collect();
    names.sort();
    assert_eq!(names, ["a.mzXML", "b.mzXML"], "{out:?}");
}

#[test]
fn a_folder_with_only_an_archive_says_how_to_unpack_it() {
    let dir = folder("only_zip");
    std::fs::create_dir_all(dir.join("in/deep")).unwrap();
    std::fs::write(dir.join("in/deep/runs.zip"), b"x").unwrap();
    let o = convert(&[p(&dir.join("in")), "--out", p(&dir.join("out"))]);
    assert_eq!(o.code, 4, "{}", o.stderr);
    assert!(
        o.stderr.contains("runs.zip") && o.stderr.contains("file unzip"),
        "{}",
        o.stderr
    );
}
