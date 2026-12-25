//! Tests of `path_text.rs`: a file whose name and folder are not UTF-8 (one Latin-1 byte each) opens and is remembered from every entrance.

use super::*;
use crate::dropped::Dropped;
use crate::opening::plan_from_args;
use crate::recent::{Kind, Recent};
use crate::session_last::Last;
use crate::store::Store;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

/// A folder with one invented file; the path on the disk and its text.
fn old_disk() -> (tempfile::TempDir, PathBuf, String) {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join(OsStr::from_bytes(b"citt\xe0"));
    std::fs::create_dir(&dir).unwrap();
    let p = dir.join(OsStr::from_bytes(b"prova \xe8.mzML"));
    std::fs::write(&p, b"x").unwrap();
    let text = p.to_string_lossy().into_owned();
    assert!(!Path::new(&text).exists());
    (t, p, text)
}

#[test]
fn the_text_of_a_path_leads_to_the_file() {
    let (_t, p, text) = old_disk();
    assert_eq!(real(text.into()), p);
    assert_eq!(real(p.clone()), p);
}

#[test]
fn a_text_that_fits_two_files_or_none_stays_as_it_is() {
    let (_t, p, text) = old_disk();
    std::fs::write(
        p.with_file_name(OsStr::from_bytes(b"prova \xe9.mzML")),
        b"y",
    )
    .unwrap();
    assert_eq!(real(text.clone().into()), PathBuf::from(&text));
    let none = PathBuf::from(text.replace("prova", "other"));
    assert_eq!(real(none.clone()), none);
}

#[test]
fn a_name_that_really_holds_the_replacement_character_is_kept() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("a\u{FFFD}.mzML");
    std::fs::write(&p, b"x").unwrap();
    std::fs::write(t.path().join(OsStr::from_bytes(b"a\xe0.mzML")), b"y").unwrap();
    assert_eq!(real(p.clone()), p);
}

#[test]
fn it_opens_from_the_command_line_and_from_a_second_launch() {
    let (t, p, text) = old_disk();
    let first: Vec<OsString> = vec!["--x".into(), p.clone().into()];
    assert_eq!(plan_from_args(&first, None).files, std::slice::from_ref(&p));
    let second = [text.strip_prefix(t.path().to_str().unwrap()).unwrap()[1..].to_string()];
    assert_eq!(plan_from_args(&second, Some(t.path())).files, [p]);
}

#[test]
fn it_opens_when_dropped_and_only_then() {
    let (_t, p, text) = old_disk();
    let d = Dropped::default();
    assert!(d.take(vec![text.clone()]).is_empty());
    d.note([PathBuf::from(&text)]); // the webview gives the text of the path
    assert_eq!(d.take(vec![text.clone()]), [p]);
    assert!(d.take(vec![text]).is_empty());
}

#[test]
fn the_recent_list_and_the_last_session_find_it_again() {
    let (t, p, _) = old_disk();
    let mut r = Recent::default();
    r.add(vec![p.clone()], Kind::File, 1);
    r.save(t.path()).unwrap();
    assert_eq!(
        Recent::load(t.path()).paths(0).unwrap(),
        std::slice::from_ref(&p)
    );
    Last::keep(t.path(), vec![p.clone()]).unwrap();
    assert_eq!(Last::load(t.path()).paths, std::slice::from_ref(&p));
    crate::session_work::keep(t.path(), std::slice::from_ref(&p)).unwrap();
    assert_eq!(Last::load(t.path()).paths, [p]);
}

#[test]
fn the_store_finds_it_after_a_restart() {
    let (t, p, _) = old_disk();
    let mut s = Store::default();
    s.set_dir(t.path().join("data"));
    s.put("prova.mzML", p.clone(), None).unwrap();
    let mut s = Store::default();
    s.set_dir(t.path().join("data"));
    assert_eq!(s.list().unwrap()[0].1.path, p);
}

#[test]
fn a_file_of_the_pointed_folder_is_found_by_its_text() {
    let (t, p, text) = old_disk();
    let rel = &text[t.path().to_str().unwrap().len() + 1..];
    assert_eq!(crate::folder::resolve(t.path(), rel), Some(p));
}
