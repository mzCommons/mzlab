//! Upgrade from a temporary Flow directory, with both a direct move and
//! the cross-device error returned for a separate temporary mount.

#[path = "../src/flow_migration.rs"]
mod migration;

use std::{fs, io, path::Path};

const RESULT: &str = "runs/run1/out/batch.json";

fn seed(old: &Path) {
    fs::create_dir_all(old.join("runs/run1/out")).unwrap();
    fs::write(old.join(RESULT), b"{}").unwrap();
}

fn cross(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::CrossesDevices.into())
}

#[test]
fn a_fresh_install_does_not_create_an_empty_flow_root() {
    let t = tempfile::tempdir().unwrap();
    migration::migrate(&t.path().join("absent"), t.path()).unwrap();
    assert!(!t.path().join("flow").exists());
}

#[test]
fn a_local_move_keeps_the_previous_results() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    seed(&old);
    migration::migrate(&old, t.path()).unwrap();
    assert!(!old.exists());
    assert_eq!(fs::read(t.path().join("flow").join(RESULT)).unwrap(), b"{}");
}

#[test]
fn a_cross_device_upgrade_publishes_once_and_keeps_newer_results() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let cache = t.path().join("cache");
    seed(&old);
    migration::migrate_with(&old, &cache, cross).unwrap();
    let result = cache.join("flow").join(RESULT);
    assert_eq!(fs::read(&result).unwrap(), b"{}");
    fs::write(&result, b"new").unwrap();
    migration::migrate(&old, &cache).unwrap();
    assert_eq!(fs::read(result).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn a_failed_copy_leaves_no_partial_root_and_can_be_retried() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let cache = t.path().join("cache");
    seed(&old);
    let link = old.join("link");
    std::os::unix::fs::symlink(t.path(), &link).unwrap();
    assert!(migration::migrate_with(&old, &cache, cross).is_err());
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
    assert_eq!(fs::read(old.join(RESULT)).unwrap(), b"{}");
    fs::remove_file(link).unwrap();
    migration::migrate_with(&old, &cache, cross).unwrap();
    assert_eq!(fs::read(cache.join("flow").join(RESULT)).unwrap(), b"{}");
}
