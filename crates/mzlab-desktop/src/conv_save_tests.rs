//! `replace_with_copy`: saving a file over itself, over its hard link and over another file, and a copy that fails.

use super::replace_with_copy;
use std::fs;
use std::path::PathBuf;

const TEXT: &[u8] = b"<mzML>whole</mzML>";

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_save_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn names(d: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn a_file_saved_over_itself_or_its_link_keeps_its_bytes() {
    let d = folder("self");
    let (a, b) = (d.join("a.mzML"), d.join("b.mzML"));
    fs::write(&a, TEXT).unwrap();
    assert_eq!(replace_with_copy(&a, &a).unwrap(), TEXT.len() as u64);
    assert_eq!(fs::read(&a).unwrap(), TEXT);
    // «Save the mzML files…» links the file into the folder; saving it again there is a copy over the same bytes
    fs::hard_link(&a, &b).unwrap();
    assert_eq!(replace_with_copy(&a, &b).unwrap(), TEXT.len() as u64);
    assert_eq!(fs::read(&a).unwrap(), TEXT);
    assert_eq!(fs::read(&b).unwrap(), TEXT);
    assert_eq!(names(&d), ["a.mzML", "b.mzML"]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn another_file_is_replaced_only_by_a_whole_copy() {
    let d = folder("other");
    let (a, b) = (d.join("a.mzML"), d.join("b.mzML"));
    fs::write(&a, TEXT).unwrap();
    fs::write(&b, b"an older and much longer file than the new one").unwrap();
    assert!(replace_with_copy(&d.join("gone.mzML"), &b).is_err());
    assert_eq!(fs::read(&b).unwrap().len(), 46);
    replace_with_copy(&a, &b).unwrap();
    assert_eq!(fs::read(&b).unwrap(), TEXT);
    assert_eq!(names(&d), ["a.mzML", "b.mzML"]);
    let _ = fs::remove_dir_all(&d);
}
