//! Tests of `sys_command.rs`: the environment a system program gets when mzLab runs in an AppImage.

use super::appimage::changes;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

/// The environment after `changes`, for an image mounted in `/tmp/.mount_mz`.
fn after(vars: &[(&str, &str)]) -> BTreeMap<String, String> {
    let os = |s: &str| OsString::from(s);
    let mut env: BTreeMap<OsString, OsString> = vars.iter().map(|(k, v)| (os(k), os(v))).collect();
    for (k, v) in changes(env.clone().into_iter(), Path::new("/tmp/.mount_mz")) {
        match v {
            Some(v) => env.insert(k, v),
            None => env.remove(&k),
        };
    }
    let text = |s: OsString| s.into_string().unwrap();
    env.into_iter().map(|(k, v)| (text(k), text(v))).collect()
}

#[test]
fn nothing_of_the_image_is_left() {
    let env = after(&[
        ("APPDIR", "/tmp/.mount_mz"),
        ("APPIMAGE", "/home/u/mzLab.AppImage"),
        (
            "LD_LIBRARY_PATH",
            "/tmp/.mount_mz/usr/lib/:/tmp/.mount_mz/lib/:",
        ),
        ("PYTHONHOME", "/tmp/.mount_mz/usr/"),
        ("GIO_MODULE_DIR", "/tmp/.mount_mz//usr/lib/gio/modules"),
        ("GTK_EXE_PREFIX", "/tmp/.mount_mz//usr"),
        ("GTK_THEME", "Adwaita:light"),
        (
            "GI_TYPELIB_PATH",
            "/tmp/.mount_mz//usr/lib/girepository-1.0",
        ),
        ("HOME", "/home/u"),
        ("LANG", "it_IT.UTF-8"),
    ]);
    let left: Vec<&str> = env.keys().map(String::as_str).collect();
    assert_eq!(left, ["HOME", "LANG"]);
}

#[test]
fn the_entries_of_the_user_stay_in_their_order() {
    let env = after(&[
        (
            "PATH",
            "/tmp/.mount_mz/usr/bin/:/tmp/.mount_mz/bin/:/home/u/bin:/usr/bin",
        ),
        ("LD_LIBRARY_PATH", "/tmp/.mount_mz/usr/lib/:/opt/cuda/lib"),
        (
            "XDG_DATA_DIRS",
            "/tmp/.mount_mz/usr/share/:/tmp/.mount_mz/usr/share:/usr/share:/usr/share/gnome:/usr/local/share",
        ),
        ("PYTHONPATH", "/home/u/py"),
    ]);
    assert_eq!(env["PATH"], "/home/u/bin:/usr/bin");
    assert_eq!(env["LD_LIBRARY_PATH"], "/opt/cuda/lib");
    assert_eq!(
        env["XDG_DATA_DIRS"],
        "/usr/share:/usr/share/gnome:/usr/local/share"
    );
    assert_eq!(env["PYTHONPATH"], "/home/u/py");
}

#[test]
fn a_data_list_that_was_not_set_is_not_set_again() {
    let env = after(&[(
        "XDG_DATA_DIRS",
        "/tmp/.mount_mz/usr/share/:/tmp/.mount_mz/usr/share:/usr/share:",
    )]);
    assert!(env.is_empty(), "{env:?}");
}

#[test]
fn a_folder_with_a_similar_name_is_not_the_image() {
    let env = after(&[("PATH", "/tmp/.mount_mz/bin:/tmp/.mount_mz2/bin")]);
    assert_eq!(env["PATH"], "/tmp/.mount_mz2/bin");
}
