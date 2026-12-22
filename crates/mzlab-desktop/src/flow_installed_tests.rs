use super::*;

fn folder() -> (tempfile::TempDir, Folder) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(META)).unwrap();
    std::fs::write(dir.path().join("pack.mzlib"), "a package").unwrap();
    std::fs::write(dir.path().join(META).join("list.msp.mzlib"), "an index").unwrap();
    let libs = Folder::new(dir.path().to_path_buf());
    (dir, libs)
}

#[test]
fn a_package_is_its_file_and_a_source_is_its_index() {
    let (dir, libs) = folder();
    let at = |id: &str| file_of(&libs, id, "x.mzlib", "").unwrap();
    assert_eq!(at("f:pack.mzlib"), dir.path().join("pack.mzlib"));
    assert_eq!(
        at("f:list.msp"),
        dir.path().join(META).join("list.msp.mzlib")
    );
}

#[test]
fn a_library_that_is_not_in_the_folder_is_named_by_the_error() {
    let (_dir, libs) = folder();
    for id in [
        "f:gone.mzlib",
        "f:../pack.mzlib",
        "f:/etc/hosts",
        "lib7x",
        "",
    ] {
        let e = file_of(&libs, id, "gone.mzlib", "").unwrap_err();
        assert_eq!(e.key, "err.flow.library.missing", "{id}");
        assert!(format!("{e:?}").contains("gone.mzlib"), "{e:?}");
    }
}

#[test]
fn a_library_with_another_content_is_refused_also_after_it_was_seen() {
    let (dir, libs) = folder();
    let sha = mzlab_core::budget::sha256_hex(b"a package");
    let ask = || file_of(&libs, "f:pack.mzlib", "pack.mzlib", &sha);
    ask().unwrap();
    ask().unwrap();
    std::fs::write(dir.path().join("pack.mzlib"), "another package").unwrap();
    let e = ask().unwrap_err();
    assert_eq!(e.key, "err.flow.library.changed");
    assert!(format!("{e:?}").contains("pack.mzlib"), "{e:?}");
}
