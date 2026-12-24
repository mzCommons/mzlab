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
        !try_install(t.path(), &a, b"not an archive").unwrap(),
        "a damaged archive falls back"
    );
    assert_eq!(binary(&a), "old");
}

/// An update archive with one more entry of type `kind` at `path` (its link target `to`), then the files of `after`.
fn archive_with(kind: tar::EntryType, path: &str, to: &str, after: &[(&str, &str)]) -> Vec<u8> {
    let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    let mut add = |kind: tar::EntryType, path: &str, to: Option<&str>, body: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(kind);
        h.set_size(body.len() as u64);
        h.set_mode(0o755);
        match to {
            Some(to) => b.append_link(&mut h, path, to).unwrap(),
            None => b.append_data(&mut h, path, body).unwrap(),
        }
    };
    let file = tar::EntryType::Regular;
    add(
        file,
        "mzLab.app/Contents/Info.plist",
        None,
        plist("io.example.mz").as_bytes(),
    );
    add(kind, path, (!to.is_empty()).then_some(to), b"");
    for (p, body) in after {
        add(file, p, None, body.as_bytes());
    }
    b.into_inner().unwrap().finish().unwrap()
}

#[cfg(unix)]
#[test]
fn an_archive_with_a_link_or_a_device_is_refused_and_writes_nothing_outside() {
    let t = tempfile::tempdir().unwrap();
    let a = app(t.path(), "io.example.mz", "old");
    let out = t.path().join("outside");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("kept.txt"), "mine").unwrap();
    let (dir, kept) = (
        out.to_string_lossy().into_owned(),
        out.join("kept.txt").to_string_lossy().into_owned(),
    );
    let at = "mzLab.app/Contents/x";
    let through = [("mzLab.app/Contents/x/new.txt", "written")];
    for (what, bytes) in [
        (
            "a link to a folder, then a file through it",
            archive_with(tar::EntryType::Symlink, at, &dir, &through),
        ),
        (
            "a hard link to a file outside",
            archive_with(tar::EntryType::Link, at, &kept, &[]),
        ),
        (
            "a link that stays inside",
            archive_with(tar::EntryType::Symlink, at, "Info.plist", &[]),
        ),
        ("a pipe", archive_with(tar::EntryType::Fifo, at, "", &[])),
    ] {
        let r = unpack(&bytes, &t.path().join("staged"));
        assert!(!out.join("new.txt").exists(), "{what}: written outside");
        let e = r.expect_err(what);
        assert!(refused(&e), "{what}: {e}");
        assert!(
            e.to_string().contains(at),
            "{what}: the entry is named: {e}"
        );
        // the plugin would unpack the same archive with no check: a refusal is no reason to hand it over
        let told = try_install(t.path(), &a, &bytes).expect_err(what);
        assert!(told.contains("refused"), "{what}: {told}");
        assert_eq!(binary(&a), "old", "{what}");
    }
    assert_eq!(fs::read_to_string(out.join("kept.txt")).unwrap(), "mine");
}

/// The bundle has no framework, so its archive holds folders and plain files only. A framework brings links: `unpack` must then let the inner ones through.
#[test]
fn the_mac_bundle_asks_for_no_framework() {
    let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    assert_eq!(
        conf["bundle"]["macOS"]["frameworks"],
        serde_json::Value::Null
    );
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

#[test]
fn a_new_app_goes_where_there_is_none_and_over_the_one_already_there() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("Applications").join("mzlab.app");
    install_new(&dest, &archive("org.mzlab", "2", &[]), &mut no_note).unwrap();
    assert_eq!(binary(&dest), "2");
    let id = dir_id(&dest);
    install_new(&dest, &archive("org.mzlab", "3", &[]), &mut no_note).unwrap();
    assert_eq!((binary(&dest), dir_id(&dest)), ("3".into(), id));
    assert_eq!(fs::read_dir(dest.parent().unwrap()).unwrap().count(), 1);
    // another program under the same name is left alone
    assert!(install_new(&dest, &archive("org.other", "4", &[]), &mut no_note).is_err());
    assert_eq!(binary(&dest), "3");
}

#[test]
fn an_archive_with_no_app_leaves_no_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("mzlab.app");
    assert!(install_new(&dest, b"no archive", &mut no_note).is_err());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
