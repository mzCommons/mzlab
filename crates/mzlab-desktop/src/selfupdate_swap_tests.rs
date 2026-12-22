//! Tests of the in-place macOS install: the `.app` folder keeps its file ID, only `Contents/` changes, and every refusal leaves the old bundle whole.

use super::*;

fn plist(id: &str) -> String {
    format!("<?xml version=\"1.0\"?>\n<plist><dict>\n  <key>CFBundleIdentifier</key>\n  <string>{id}</string>\n</dict></plist>\n")
}

/// A fake bundle `<dir>/mzLab.app` with a plist and one binary whose text says the version.
fn app(dir: &Path, id: &str, version: &str) -> PathBuf {
    let a = dir.join("mzLab.app");
    fs::create_dir_all(a.join("Contents/MacOS")).unwrap();
    fs::write(a.join("Contents/Info.plist"), plist(id)).unwrap();
    fs::write(a.join("Contents/MacOS/mzlab"), version).unwrap();
    a
}

/// The `.tar.gz` of an update: `mzLab.app/Contents/...` plus optional extra top-level files.
fn archive(id: &str, version: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    let mut add = |path: &str, body: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        b.append_data(&mut h, path, body).unwrap();
    };
    add("mzLab.app/Contents/Info.plist", plist(id).as_bytes());
    add("mzLab.app/Contents/MacOS/mzlab", version.as_bytes());
    for (p, body) in extra {
        add(p, body.as_bytes());
    }
    b.into_inner().unwrap().finish().unwrap()
}

fn binary(a: &Path) -> String {
    fs::read_to_string(a.join("Contents/MacOS/mzlab")).unwrap()
}

fn no_note(_: &str) {}

#[test]
fn reads_the_bundle_identifier() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "1");
    assert_eq!(bundle_identifier(&a).as_deref(), Some("io.example.mz"));
    assert_eq!(bundle_identifier(&t.path().join("none.app")), None);
}

#[test]
fn install_keeps_the_app_folder_and_swaps_contents() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let before = dir_id(&a);
    let mut notes = Vec::new();
    install(&a, &archive("io.example.mz", "new", &[]), &mut |l| {
        notes.push(l.to_string())
    })
    .unwrap();
    assert_eq!(binary(&a), "new");
    assert_eq!(
        dir_id(&a),
        before,
        "the Dock follows this folder: it must be the same one"
    );
    assert_eq!(
        notes.len(),
        2,
        "one note before the swap and one after: {notes:?}"
    );
}

#[test]
fn a_changed_identifier_refuses_and_changes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let e = install(&a, &archive("io.example.other", "new", &[]), &mut no_note).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::InvalidData);
    assert_eq!(binary(&a), "old");
}

#[test]
fn a_bundle_with_other_top_level_entries_is_left_to_the_plugin() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let e = install(
        &a,
        &archive("io.example.mz", "new", &[("mzLab.app/Extra.txt", "x")]),
        &mut no_note,
    )
    .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::InvalidData);
    assert_eq!(binary(&a), "old");
    assert!(
        !try_install(t.path(), &a, b"not an archive"),
        "a damaged archive falls back"
    );
    assert_eq!(binary(&a), "old");
}

#[test]
fn restore_puts_the_copy_back_in_the_same_folder() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let copy = app(&t.path().join("prev"), "io.example.mz", "old");
    install(&a, &archive("io.example.mz", "broken", &[]), &mut no_note).unwrap();
    let id = dir_id(&a);
    restore(&a, &copy).unwrap();
    assert_eq!(binary(&a), "old");
    assert_eq!(dir_id(&a), id);
}

#[test]
fn without_an_atomic_exchange_two_renames_do_the_same() {
    fn no_exchange(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let staged = app(&t.path().join("stage"), "io.example.mz", "new");
    let before = dir_id(&a);
    swap_with(&a, &staged, no_exchange).unwrap();
    assert_eq!(binary(&a), "new");
    assert_eq!(dir_id(&a), before);
    assert!(
        staged.join(OLD).is_dir(),
        "the old contents wait in the scratch folder"
    );
}

#[test]
fn a_failed_second_rename_puts_the_old_contents_back() {
    fn no_exchange(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let staged = t.path().join("stage"); // no Contents/ in it: the second rename fails
    fs::create_dir_all(&staged).unwrap();
    assert!(swap_with(&a, &staged, no_exchange).is_err());
    assert_eq!(binary(&a), "old");
}

#[test]
fn the_scratch_folder_goes_away() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let path = {
        let s = Staging::new(&a).unwrap();
        assert!(s.path().is_dir());
        s.path().to_path_buf()
    };
    assert!(!path.exists());
}

#[test]
fn failed_rollback_retains_the_only_copy_and_names_it() {
    let t = tempfile::tempdir().unwrap();
    let unit = app(t.path(), "io.example.mz", "old");
    let stage = Staging::new(&unit).unwrap();
    let old = stage.path().join(OLD);
    let error = swap_using(
        &unit,
        stage.path(),
        |_, _| Err(io::ErrorKind::Unsupported.into()),
        |from, to| {
            if to.ends_with(CONTENTS) {
                Err(io::ErrorKind::StorageFull.into())
            } else {
                fs::rename(from, to)
            }
        },
    )
    .unwrap_err();
    drop(stage);
    assert!(error.to_string().contains(&old.display().to_string()));
    assert!(old.is_dir());
    fs::rename(&old, unit.join(CONTENTS)).unwrap();
    assert_eq!(binary(&unit), "old");
    fs::remove_dir(old.parent().unwrap()).unwrap();
}
