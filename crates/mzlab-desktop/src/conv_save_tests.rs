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

#[test]
fn failed_batch_copy_never_publishes_and_retry_works() {
    use std::io::Read;
    struct Full;
    impl Read for Full {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::StorageFull.into())
        }
    }
    let d = tempfile::tempdir().unwrap();
    let dest = d.path().join("run.mzML");
    let len = TEXT.len() as u64;
    let err = super::publish(TEXT.take(4).chain(Full), len, &dest, false).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::StorageFull);
    assert!(super::publish(TEXT.take(4), len, &dest, false).is_err());
    assert!(names(d.path()).is_empty());
    super::publish(TEXT, len, &dest, false).unwrap();
    assert!(super::publish(&b"other"[..], 5, &dest, false).is_err());
    assert_eq!(fs::read(dest).unwrap(), TEXT);
    assert_eq!(names(d.path()), ["run.mzML"]);
}

#[cfg(target_os = "linux")]
#[test]
fn batch_save_across_mounts() {
    use std::os::unix::fs::MetadataExt;
    let Ok(a) = tempfile::tempdir_in("/dev/shm") else {
        return;
    };
    let Ok(b) = tempfile::tempdir_in("/tmp") else {
        return;
    };
    if fs::metadata(a.path()).unwrap().dev() == fs::metadata(b.path()).unwrap().dev() {
        return;
    }
    let from = a.path().join("source");
    let to = b.path().join("run.mzML");
    fs::write(&from, TEXT).unwrap();
    super::save_new(&from, &to).unwrap();
    assert_eq!(fs::read(to).unwrap(), TEXT);
    assert_eq!(names(b.path()), ["run.mzML"]);
}

#[test]
fn a_blocked_destination_keeps_its_bytes_and_the_user_can_retry() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("source.mzML");
    let b = d.path().join("result.mzML");
    fs::write(&a, TEXT).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        fs::write(&b, b"old").unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&b)
            .unwrap();
        let error = replace_with_copy(&a, &b).unwrap_err();
        assert!(error.to_string().contains("writable location"), "{error}");
        drop(lock);
        assert_eq!(names(d.path()), ["result.mzML", "source.mzML"]);
        assert_eq!(fs::read(&b).unwrap(), b"old");
    }
    #[cfg(not(windows))]
    {
        // An open file can be replaced on Unix. A nonempty directory cannot.
        fs::create_dir(&b).unwrap();
        let old = b.join("old");
        fs::write(&old, b"old").unwrap();
        replace_with_copy(&a, &b).unwrap_err();
        assert_eq!(fs::read(&old).unwrap(), b"old");
        assert_eq!(names(d.path()), ["result.mzML", "source.mzML"]);
        fs::remove_file(old).unwrap();
        fs::remove_dir(&b).unwrap();
    }
    replace_with_copy(&a, &b).unwrap();
    assert_eq!(fs::read(&b).unwrap(), TEXT);
}

#[cfg(unix)]
#[test]
fn a_saved_file_gets_the_mode_of_any_new_file() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let plain = d.path().join("plain");
    fs::write(&plain, TEXT).unwrap();
    let saved = d.path().join("saved.mzML");
    super::publish(TEXT, TEXT.len() as u64, &saved, false).unwrap();
    assert_eq!(mode(&saved), mode(&plain));
}
