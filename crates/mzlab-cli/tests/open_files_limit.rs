//! A Flow run with more samples than the files a process may hold open (macOS starts a program with 256): the program raises its own limit and the table is made.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

#[test]
fn a_run_with_more_samples_than_the_open_file_limit_is_complete() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/groups");
    let mut files: Vec<_> = std::fs::read_dir(data)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mzML"))
        .collect();
    files.sort();
    assert!(files.len() > 32, "{}", files.len());
    let out = tempfile::tempdir().unwrap();
    // the soft limit alone, as the system sets it: the hard one stays where it is
    let r = Command::new("sh")
        .args(["-c", "ulimit -Sn 32 && exec \"$0\" flow batch \"$@\""])
        .arg(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(&files)
        .arg("--out")
        .arg(out.path().join("run"))
        .arg("--json")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&r.stderr);
    assert_eq!(r.status.code(), Some(0), "{said}");
    let doc = String::from_utf8_lossy(&r.stdout);
    assert!(doc.contains("\"state\":\"complete\""), "{doc}");
}
