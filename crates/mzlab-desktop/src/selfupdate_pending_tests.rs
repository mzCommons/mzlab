use super::*;

#[test]
fn a_whole_signed_file_is_kept_and_returned() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload").unwrap();
    assert_eq!(
        take(d.path(), "2.0.0", |b| b == b"payload").as_deref(),
        Some(&b"payload"[..])
    );
    assert!(
        ready(d.path(), "2.0.0", |_| true),
        "taking does not delete a good file"
    );
}

#[test]
fn a_bad_signature_deletes_the_file() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload").unwrap();
    assert!(take(d.path(), "2.0.0", |_| false).is_none());
    assert!(
        !ready(d.path(), "2.0.0", |_| true),
        "gone, not only refused"
    );
}

#[test]
fn a_partial_file_is_refused_and_deleted() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload").unwrap();
    fs::write(bin(d.path(), "2.0.0"), b"pay").unwrap();
    assert!(take(d.path(), "2.0.0", |_| true).is_none());
    assert!(!bin(d.path(), "2.0.0").exists());
}

#[test]
fn a_file_without_its_record_is_refused() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload").unwrap();
    fs::remove_file(meta(d.path(), "2.0.0")).unwrap();
    assert!(take(d.path(), "2.0.0", |_| true).is_none());
}

#[test]
fn an_older_version_is_deleted_when_a_newer_one_is_kept() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "1.5.0", b"old").unwrap();
    fs::write(root(d.path()).join("1.4.0.part"), b"x").unwrap();
    store(d.path(), "2.0.0", b"new").unwrap();
    let mut left: Vec<_> = fs::read_dir(root(d.path()))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["2.0.0.bin", "2.0.0.json"]);
    assert!(
        take(d.path(), "1.5.0", |_| true).is_none(),
        "an older version is never offered"
    );
}

#[test]
fn only_a_whole_download_counts_as_waiting() {
    let d = tempfile::tempdir().unwrap();
    assert!(!any(d.path()), "no folder yet");
    fs::create_dir_all(root(d.path())).unwrap();
    fs::write(root(d.path()).join("2.0.0.part"), b"pay").unwrap();
    assert!(!any(d.path()), "a download that did not end");
    store(d.path(), "2.0.0", b"payload").unwrap();
    assert!(any(d.path()));
}

#[test]
fn a_write_that_fails_leaves_nothing_of_the_download() {
    let d = tempfile::tempdir().unwrap();
    // a folder where the record goes: the program is written, the record is not
    fs::create_dir_all(meta(d.path(), "2.0.0")).unwrap();
    assert!(store(d.path(), "2.0.0", b"payload").is_err());
    assert!(!root(d.path()).join("2.0.0.part").exists());
    assert!(!any(d.path()));
}

#[test]
fn downloads_that_did_not_end_are_dropped_and_whole_ones_stay() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload").unwrap();
    fs::write(root(d.path()).join("2.0.0.part"), b"pay").unwrap();
    fs::write(root(d.path()).join("3.0.0.part"), b"p").unwrap();
    drop_partial(d.path());
    assert!(!root(d.path()).join("2.0.0.part").exists());
    assert!(!root(d.path()).join("3.0.0.part").exists());
    assert!(take(d.path(), "2.0.0", |_| true).is_some());
}

#[test]
fn a_failure_for_lack_of_space_is_told_apart() {
    let full = io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 });
    assert!(disk_full(&format!("copy of this version: {full}")));
    assert!(disk_full("dpkg: error: No space left on device"));
    let other = io::Error::from_raw_os_error(if cfg!(windows) { 5 } else { 13 });
    assert!(!disk_full(&format!("copy of this version: {other}")));
    assert!(!disk_full("error decoding response body"));
}
