//! `emit`: whole writes, publishing and part names.

#[test]
fn a_part_left_by_a_killed_process_stops_no_write_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("x.json");
    let left = crate::flow_out::lock::part_of(&to);
    std::fs::write(&left, b"half").unwrap();
    super::write_whole(&to, b"whole").unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"whole");
    assert_eq!(std::fs::read(&left).unwrap(), b"half");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn a_name_near_the_limit_is_written_and_long_names_keep_their_own_parts() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["o".repeat(251) + ".csv", "é".repeat(125) + ".csv"] {
        let to = dir.path().join(&name);
        super::write_whole(&to, b"whole").unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"whole");
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    let part = |end: &str| crate::flow_out::lock::part_of(&dir.path().join("o".repeat(240) + end));
    assert_ne!(part("a.csv"), part("b.csv"));
}

#[test]
fn publishing_over_an_old_output_links_the_new_one_and_leaves_no_part() {
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (dir.path().join("new"), dir.path().join("out"));
    std::fs::write(&from, b"new").unwrap();
    std::fs::write(&to, b"the old output").unwrap();
    for _ in 0..2 {
        super::publish(&from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(from.metadata().unwrap().ino(), to.metadata().unwrap().ino());
    }
}

#[test]
fn an_output_that_cannot_be_written_keeps_path_and_cause_apart() {
    let to = std::path::PathBuf::from("/no-such-folder-of-mzlab/x.json");
    let o = crate::emit("x", &Some(to.clone()));
    assert_eq!(o.code, 6);
    let e = o.error.unwrap();
    assert_eq!(e.params[0], ("path".to_string(), to.display().to_string()));
    assert_eq!(e.params[1].0, "detail");
    assert!(
        o.stderr
            .starts_with("error: The output /no-such-folder-of-mzlab/x.json cannot be written."),
        "{}",
        o.stderr
    );
}

#[cfg(unix)]
#[test]
fn read_only_target_and_enospc_keep_old_file_and_leave_no_part() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let ro = dir.path().join("ro");
    std::fs::create_dir(&ro).unwrap();
    let keep = ro.join("keep.csv");
    std::fs::write(&keep, b"original").unwrap();
    let mut rp = std::fs::metadata(&keep).unwrap().permissions();
    rp.set_mode(0o444);
    std::fs::set_permissions(&keep, rp).unwrap();
    let mut dp = std::fs::metadata(&ro).unwrap().permissions();
    dp.set_mode(0o555);
    std::fs::set_permissions(&ro, dp).unwrap();

    // read-only directory: fails cleanly, preserves existing file, leaves no .part
    let err = super::write_whole(&keep, b"replacement").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(std::fs::read(&keep).unwrap(), b"original");
    assert_eq!(std::fs::read_dir(&ro).unwrap().count(), 1);

    // symlink in writable dir pointing at read-only file: preserves target
    let link = dir.path().join("sym.csv");
    std::os::unix::fs::symlink(&keep, &link).unwrap();
    assert!(super::write_whole(&link, b"replacement").is_err());
    assert_eq!(std::fs::read(&keep).unwrap(), b"original");

    // restore permissions so tempdir drops cleanly
    let mut dp = std::fs::metadata(&ro).unwrap().permissions();
    dp.set_mode(0o755);
    std::fs::set_permissions(&ro, dp).unwrap();
    let mut rp = std::fs::metadata(&keep).unwrap().permissions();
    rp.set_mode(0o644);
    std::fs::set_permissions(&keep, rp).unwrap();

    // /dev/full simulates disk full (ENOSPC)
    let full = std::path::Path::new("/dev/full");
    if full.exists() {
        let o = crate::emit("payload", &Some(full.to_path_buf()));
        assert_eq!(o.code, 6);
        assert!(o.stderr.contains("No space left on device") || o.stderr.contains("28"));
    }
}
