//! The hold of Linux with holders made up in a folder: it lasts as long as the jobs, a holder that is missing or fails leaves the turn to the next.

use super::super::Hold as _;
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A folder with `name` as a holder: it writes `held` while its command runs, as the inhibitor of a system does.
fn folder(name: &str, body: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-awake-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join(name);
    std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    d
}

fn system(d: &Path, holders: &[&'static str]) -> System {
    let path = std::env::join_paths([d, Path::new("/usr/bin"), Path::new("/bin")]).unwrap();
    System {
        holders: holders.iter().map(|h| vec![*h]).collect(),
        path: Some(path),
        held: None,
        refused: None,
    }
}

fn gone(f: &Path) -> bool {
    (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        !f.exists()
    })
}

#[test]
fn the_holder_lives_until_the_job_ends() {
    let d = folder("holds", r#"touch "$0.on"; "$@"; rm "$0.on""#);
    let on = d.join("holds.on");
    let mut s = system(&d, &["not-installed", "holds"]);
    assert!(s.take());
    assert!(on.exists());
    s.release();
    assert!(gone(&on), "the holder goes on after the job");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_holder_ends_with_the_app() {
    let d = folder("dies", r#"touch "$0.on"; "$@"; rm "$0.on""#);
    let mut s = system(&d, &["dies"]);
    assert!(s.take());
    drop(s); // the end of the app closes the input in the same way
    assert!(gone(&d.join("dies.on")));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_holder_that_fails_is_a_refusal_and_is_not_started_every_second() {
    let d = folder("fails", r#"echo x >> "$0.asked"; exit 1"#);
    let mut s = system(&d, &["fails"]);
    assert!(!s.take() && !s.take());
    assert_eq!(
        std::fs::read_to_string(d.join("fails.asked")).unwrap(),
        "x\n"
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_holder_of_the_desktop_comes_first() {
    let first = |d| holders(d)[0][0];
    assert_eq!(first("ubuntu:GNOME"), "gnome-session-inhibit");
    assert_eq!(first("KDE"), "kde-inhibit");
    assert_eq!(first("XFCE"), "systemd-inhibit");
    assert_eq!(holders("ubuntu:GNOME").len(), 2);
}
