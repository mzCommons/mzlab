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
