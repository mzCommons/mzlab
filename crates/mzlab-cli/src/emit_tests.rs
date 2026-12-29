//! Unit tests for `emit` (`write_whole`, `publish`, error params, and dangling symlinks).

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
fn write_whole_follows_dangling_symlinks_and_rejects_loops() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let d = std::env::temp_dir().join(format!("mzlab-emit-sym-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let sub = d.join("caffè space");
    let ro = d.join("ro dir");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&ro).unwrap();

    let target = sub.join("real.json");
    let link = d.join("link.json");
    symlink(&target, &link).unwrap();
    super::write_whole(&link, b"ok").unwrap();
    assert!(std::fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(std::fs::read(&target).unwrap(), b"ok");

    let ro_target = ro.join("out.json");
    let ro_link = d.join("ro_link.json");
    symlink(&ro_target, &ro_link).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let res = crate::emit("x", &Some(ro_link.clone()));
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(res.code, 6, "{}", res.stderr);
    assert!(std::fs::symlink_metadata(&ro_link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(!ro_target.exists());

    let (a, b) = (d.join("a.json"), d.join("b.json"));
    symlink(&b, &a).unwrap();
    symlink(&a, &b).unwrap();
    assert_eq!(crate::emit("x", &Some(a.clone())).code, 6);
    assert!(std::fs::symlink_metadata(&a)
        .unwrap()
        .file_type()
        .is_symlink());
    let _ = std::fs::remove_dir_all(&d);
}
