use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab-portable-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn marker_turns_it_on() {
    let h = tmp("marker");
    assert_eq!(data_root(&h, None), None);
    std::fs::write(h.join(MARKER), "").unwrap();
    assert_eq!(data_root(&h, None), Some(h.join(DATA)));
}

#[test]
fn env_flag_wins_over_the_marker() {
    let h = tmp("flag");
    assert_eq!(data_root(&h, Some("1")), Some(h.join(DATA)));
    std::fs::write(h.join(MARKER), "").unwrap();
    assert_eq!(data_root(&h, Some("0")), None);
    assert_eq!(data_root(&h, Some("yes")), Some(h.join(DATA)));
}

#[test]
fn home_is_beside_the_program() {
    let exe = Path::new("/stick/mzlab/mzlab.exe");
    assert_eq!(home_of(exe, None), Some(PathBuf::from("/stick/mzlab")));
    let app = Path::new("/stick/mzLab.AppImage");
    assert_eq!(
        home_of(Path::new("/tmp/.mount_x/usr/bin/mzlab"), Some(app)),
        Some(PathBuf::from("/stick"))
    );
    let mac = Path::new("/stick/mzLab.app/Contents/MacOS/mzlab");
    assert_eq!(home_of(mac, None), Some(PathBuf::from("/stick")));
}

// Unix paths: they are not absolute on Windows
#[cfg(unix)]
#[test]
fn a_mac_app_under_a_random_path_belongs_to_the_folder_it_was_put_in() {
    let exe = Path::new(
        "/private/var/folders/x/T/AppTranslocation/0A-1B/d/mzLab.app/Contents/MacOS/mzlab",
    );
    let stick = Path::new("/stick/mzLab.app");
    assert_eq!(home_of_mirror(exe, stick), Some(PathBuf::from("/stick")));
    // a disk, not a mirrored bundle: the usual rule stays
    assert_eq!(home_of_mirror(exe, Path::new("/dev/disk3s1")), None);
    let plain = Path::new("/stick/mzLab.app/Contents/MacOS/mzlab");
    assert_eq!(home_of_mirror(plain, stick), None);
}

#[test]
fn unwritable_stick_falls_back_to_the_system_folder() {
    let sys = Some(PathBuf::from("/sys/data"));
    assert_eq!(pick(Some(PathBuf::from("/x")), sys.clone(), |_| false), sys);
    assert_eq!(
        pick(Some(PathBuf::from("/x")), sys.clone(), |_| true),
        Some(PathBuf::from("/x"))
    );
    assert_eq!(pick(None, sys.clone(), |_| true), sys);
}

#[test]
fn the_runtime_is_the_folder_that_holds_its_program() {
    let h = tmp("runtime");
    assert_eq!(runtime_in(&h), None);
    let top = h.join(RUNTIME);
    std::fs::create_dir_all(&top).unwrap();
    // an empty folder, or a copy cut short, must not hide the web view of the PC
    assert_eq!(runtime_in(&h), None);
    for v in ["Fixed.157.x64", "Fixed.159.x64"] {
        std::fs::create_dir_all(top.join(v)).unwrap();
        std::fs::write(top.join(v).join(RUNTIME_EXE), "").unwrap();
    }
    std::fs::create_dir_all(top.join("Zebra")).unwrap();
    assert_eq!(runtime_in(&h), Some(top.join("Fixed.159.x64")));
    std::fs::write(top.join(RUNTIME_EXE), "").unwrap();
    assert_eq!(runtime_in(&h), Some(top));
}

#[test]
fn a_network_path_is_told_from_a_local_one() {
    assert!(on_network(r"\\server\stick\mzLab"));
    assert!(on_network(r"\\?\UNC\server\stick"));
    assert!(!on_network(r"\\?\E:\mzLab"));
    assert!(!on_network(r"E:\mzLab"));
}

#[test]
fn both_groups_of_app_packages_may_read_the_runtime() {
    let a = grant_args(Path::new("E:/mzLab/webview2"));
    let a: Vec<_> = a.iter().map(|s| s.to_str().unwrap()).collect();
    let want = [
        "E:/mzLab/webview2",
        "/grant",
        "*S-1-15-2-1:(OI)(CI)(RX)",
        "/grant",
        "*S-1-15-2-2:(OI)(CI)(RX)",
        "/Q",
        "/C",
    ];
    assert_eq!(a, want);
}

#[test]
fn disconnected_drive_does_not_redirect_settings_to_the_host() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let host = Some(t.path().join("host"));
    let choice = std::sync::OnceLock::new();
    assert_eq!(
        settings(&choice, Some(data.clone()), host.clone()),
        Some(data.clone())
    );
    std::fs::remove_dir(&data).unwrap();
    assert_eq!(settings(&choice, None, host.clone()), None);
    std::fs::write(&data, b"cannot create directory here").unwrap();
    assert_eq!(
        settings(&std::sync::OnceLock::new(), Some(data), host.clone()),
        host
    );
}
