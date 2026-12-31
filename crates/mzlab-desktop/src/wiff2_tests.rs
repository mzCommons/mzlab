use std::os::unix::fs::PermissionsExt;

use super::*;

/// A stand-in for `msconvert`: it writes one mzML into the folder after `-o`, or fails.
fn fake(dir: &Path, body: &str) -> PathBuf {
    let p = dir.join("msconvert");
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn the_app_converts_with_the_users_converter_and_names_what_went_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("run.wiff2");
    std::fs::write(&input, b"synthetic").unwrap();
    let out = dir.path().join("out");
    let exe = fake(dir.path(), r#"echo '<mzML/>' > "$5/run.mzML""#);
    let made = convert(std::slice::from_ref(&input), &out, Some(&exe)).unwrap();
    assert_eq!(made, vec![out.join("run.mzML")]);

    std::fs::write(&input, b"other").unwrap();
    let exe = fake(dir.path(), "exit 3");
    let why = convert(std::slice::from_ref(&input), &out, Some(&exe)).unwrap_err();
    assert!(matches!(why, Why::Failed(_)), "{why:?}");

    let none = dir.path().join("nowhere");
    let why = convert(std::slice::from_ref(&input), &out, Some(&none)).unwrap_err();
    assert_eq!(why, Why::Missing);
}
