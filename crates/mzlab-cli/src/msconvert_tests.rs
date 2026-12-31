//! `file convert` of a `.wiff2`: the user's `msconvert` (a stand-in script here) writes the mzML; without one, a clear refusal.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_wiff2_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("run.wiff2"), b"not a real file").unwrap();
    d
}

/// A converter that writes `run.mzML` into the folder after `-o` (the last argument).
fn stand_in(d: &Path, body: &str) -> PathBuf {
    let exe = d.join("msconvert");
    std::fs::write(&exe, format!("#!/bin/sh\nfor last; do :; done\n{body}\n")).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    exe
}

fn run(d: &Path, more: &[&str]) -> crate::Outcome {
    let mut args = vec![d.join("run.wiff2").display().to_string()];
    args.extend(["--out".into(), d.join("out").display().to_string()]);
    args.extend(more.iter().map(|s| s.to_string()));
    crate::convert::run(args)
}

#[test]
fn the_users_converter_writes_the_mzml() {
    let d = folder("made");
    let exe = stand_in(
        &d,
        "echo '<mzML><run><spectrumList count=\"0\"/></run></mzML>' > \"$last/run.mzML\"",
    );
    let o = run(&d, &["--msconvert", &exe.display().to_string()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(d.join("out/run.mzML").is_file());
    let again = run(&d, &["--msconvert", &exe.display().to_string()]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert!(again.stderr.contains("1 skipped"), "{}", again.stderr);
    std::fs::remove_file(d.join("out/run.mzML")).unwrap();
    std::fs::write(d.join("out/run.mzML"), b"something else").unwrap();
    let other = run(&d, &["--msconvert", &exe.display().to_string()]);
    assert_eq!(
        other.code, 1,
        "a different file is not replaced without --fresh"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_or_failing_converter_is_told() {
    let d = folder("none");
    let none = run(
        &d,
        &["--msconvert", &d.join("nothing").display().to_string()],
    );
    assert_eq!(none.code, 4);
    assert!(
        none.stderr.contains("msconvert was not found"),
        "{}",
        none.stderr
    );
    let exe = stand_in(&d, "exit 3");
    let failed = run(&d, &["--msconvert", &exe.display().to_string()]);
    assert_eq!(failed.code, 1, "{}", failed.stderr);
    let mixed = run(&d, &["--sample", "1"]);
    assert_eq!(mixed.code, 2);
    let _ = std::fs::remove_dir_all(&d);
}
