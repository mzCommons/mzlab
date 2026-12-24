use super::*;

const NONE: serde_json::Value = serde_json::Value::Null;

#[test]
fn a_whole_signed_file_is_kept_and_returned() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload", &NONE).unwrap();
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
    store(d.path(), "2.0.0", b"payload", &NONE).unwrap();
    assert!(take(d.path(), "2.0.0", |_| false).is_none());
    assert!(
        !ready(d.path(), "2.0.0", |_| true),
        "gone, not only refused"
    );
}

#[test]
fn a_partial_file_is_refused_and_deleted() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload", &NONE).unwrap();
    fs::write(bin(d.path(), "2.0.0"), b"pay").unwrap();
    assert!(take(d.path(), "2.0.0", |_| true).is_none());
    assert!(!bin(d.path(), "2.0.0").exists());
}

#[test]
fn a_file_without_its_record_is_refused() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "2.0.0", b"payload", &NONE).unwrap();
    fs::remove_file(meta(d.path(), "2.0.0")).unwrap();
    assert!(take(d.path(), "2.0.0", |_| true).is_none());
}

#[test]
fn an_older_version_is_deleted_when_a_newer_one_is_kept() {
    let d = tempfile::tempdir().unwrap();
    store(d.path(), "1.5.0", b"old", &NONE).unwrap();
    fs::write(root(d.path()).join("1.4.0.part"), b"x").unwrap();
    store(d.path(), "2.0.0", b"new", &NONE).unwrap();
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
    store(d.path(), "2.0.0", b"payload", &NONE).unwrap();
    assert!(any(d.path()));
}

#[test]
fn the_kept_build_of_main_comes_with_its_list_and_a_release_does_not() {
    let d = tempfile::tempdir().unwrap();
    let v = "4.0.1-main.203001020304";
    let list = serde_json::json!({"version": v, "platforms": {}});
    assert!(build(d.path()).is_none(), "no folder yet");
    store(d.path(), v, b"payload", &list).unwrap();
    assert_eq!(build(d.path()), Some(list.clone()));
    fs::remove_file(bin(d.path(), v)).unwrap();
    assert!(build(d.path()).is_none(), "the list without the file");
    store(d.path(), v, b"payload", &NONE).unwrap();
    assert!(build(d.path()).is_none(), "kept with no list");
    store(d.path(), "4.0.1", b"payload", &list).unwrap();
    assert!(build(d.path()).is_none(), "a release");
}
