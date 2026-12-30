//! Only a temporary file created by this unpack may be published or removed.
use super::{DirFiles, FileSink};
use std::fs;

#[test]
fn an_occupied_temporary_name_survives_publication_and_discard() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let existing = root.join(".sample.txt.mzpack-tmp");
    fs::write(&existing, b"keep").unwrap();
    let mut sink = DirFiles {
        root: root.to_path_buf(),
        cur: None,
    };
    for keep in [false, true] {
        sink.begin("sample.txt").unwrap();
        sink.write(b"payload").unwrap();
        sink.end(keep).unwrap();
        assert_eq!(fs::read(&existing).unwrap(), b"keep");
        assert_eq!(root.join("sample.txt").exists(), keep);
        assert_eq!(
            fs::read_dir(root).unwrap().count(),
            if keep { 2 } else { 1 }
        );
    }
    assert_eq!(fs::read(root.join("sample.txt")).unwrap(), b"payload");
}

#[test]
fn a_failed_rename_removes_only_the_new_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let target = root.join("sample.txt");
    fs::create_dir(&target).unwrap();
    let mut sink = DirFiles {
        root: root.to_path_buf(),
        cur: None,
    };
    sink.begin("sample.txt").unwrap();
    sink.write(b"payload").unwrap();
    assert!(sink.end(true).is_err());
    assert!(target.is_dir());
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}

#[test]
fn abandoning_an_unfinished_file_leaves_existing_names_alone() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let existing = root.join(".sample.txt.mzpack-tmp");
    fs::write(&existing, b"keep").unwrap();
    let mut sink = DirFiles {
        root: root.to_path_buf(),
        cur: None,
    };
    sink.begin("sample.txt").unwrap();
    sink.write(b"payload").unwrap();
    drop(sink);
    assert_eq!(fs::read(existing).unwrap(), b"keep");
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}
