//! «Open these files with mzLab» (`src/assoc.rs`): the four kinds, the MIME definition, the edit of `mimeapps.list` and the whole Linux apply in a temporary home.

use mzlab_desktop::assoc::{
    apply_linux, default_of, desktop_text, find_desktop, follow_appimage, mime_xml, outside,
    set_defaults, standing_linux, Dirs, Standing, KINDS,
};
use std::path::Path;

fn dirs(root: &Path) -> Dirs {
    Dirs {
        config_home: root.join("config"),
        data_home: root.join("data"),
        data_dirs: vec![root.join("sys")],
    }
}

#[test]
fn the_kinds_are_the_ones_of_the_bundle_configuration() {
    let conf: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap(),
    )
    .unwrap();
    let list = conf["bundle"]["fileAssociations"].as_array().unwrap();
    for k in &KINDS {
        let entry = list
            .iter()
            .find(|e| {
                e["ext"][0]
                    .as_str()
                    .is_some_and(|x| x.eq_ignore_ascii_case(k.ext))
            })
            .unwrap_or_else(|| panic!("{} is not associated in tauri.conf.json", k.ext));
        assert_eq!(entry["mimeType"], k.mime, "the MIME type of {}", k.ext);
    }
    let known = mzlab_desktop::opening::associated_extensions();
    assert!(
        KINDS.iter().all(|k| known.iter().any(|e| e == k.ext)),
        "every offered kind is an extension the app opens"
    );
}

#[test]
fn raw_is_claimed_by_content_and_the_companion_keeps_both_extensions() {
    let x = mime_xml();
    assert!(x.contains(r#"<glob pattern="*.wiff.scan"/>"#));
    let raw = x
        .split("application/x-thermo-raw")
        .nth(1)
        .unwrap()
        .split("</mime-type>")
        .next()
        .unwrap();
    assert!(
        raw.contains("<magic") && raw.contains("\\001\\241F"),
        "a photo .raw must not be taken by name alone"
    );
    assert_eq!(
        x.matches("<magic").count(),
        1,
        "only the shared extension needs a content rule"
    );
}

#[test]
fn mimeapps_edit_keeps_the_rest_and_sets_each_type_once() {
    let before = "[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\napplication/x-mzml=old.desktop;\nimage/png=viewer.desktop;\n\n[Removed Associations]\nx/y=z.desktop;\n";
    let after = set_defaults(
        before,
        "mzlab.desktop",
        &["application/x-mzml", "application/x-sciex-wiff"],
    );
    assert_eq!(
        default_of(&after, "application/x-mzml").as_deref(),
        Some("mzlab.desktop")
    );
    assert_eq!(
        default_of(&after, "application/x-sciex-wiff").as_deref(),
        Some("mzlab.desktop")
    );
    assert_eq!(
        default_of(&after, "image/png").as_deref(),
        Some("viewer.desktop"),
        "other programs keep their types"
    );
    assert!(
        after.contains("[Added Associations]\ntext/plain=a.desktop;")
            && after.contains("[Removed Associations]\nx/y=z.desktop;")
    );
    assert_eq!(after.matches("application/x-mzml=").count(), 1);
    assert_eq!(
        set_defaults(
            &after,
            "mzlab.desktop",
            &["application/x-mzml", "application/x-sciex-wiff"]
        ),
        after,
        "a second run changes nothing"
    );
    // no file yet, and a file without the section
    assert_eq!(
        set_defaults("", "m.desktop", &["a/b"]),
        "[Default Applications]\na/b=m.desktop;\n"
    );
    assert_eq!(
        set_defaults(
            "[Added Associations]\nc/d=e.desktop;\n",
            "m.desktop",
            &["a/b"]
        ),
        "[Added Associations]\nc/d=e.desktop;\n\n[Default Applications]\na/b=m.desktop;\n"
    );
}

#[test]
fn installed_package_is_used_and_nothing_else_is_written_beside_the_user_files() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    std::fs::create_dir_all(d.data_dirs[0].join("applications")).unwrap();
    std::fs::write(
        d.data_dirs[0].join("applications/mzlab.desktop"),
        "[Desktop Entry]\n",
    )
    .unwrap();
    assert_eq!(find_desktop(&d).as_deref(), Some("mzlab.desktop"));
    assert_eq!(
        standing_linux(&d, None),
        Standing::Other,
        "installed but not chosen"
    );
    let a = apply_linux(&d, None);
    assert_eq!((a.outcome, a.done.len(), a.skipped.len()), ("done", 4, 0));
    assert_eq!(standing_linux(&d, None), Standing::Default);
    let list = std::fs::read_to_string(d.config_home.join("mimeapps.list")).unwrap();
    assert!(KINDS
        .iter()
        .all(|k| default_of(&list, k.mime).as_deref() == Some("mzlab.desktop")));
    assert!(d.data_home.join("mime/packages/mzlab.xml").is_file());
    assert!(
        !d.data_home.join("applications/mzlab.desktop").exists(),
        "the package already has its file"
    );
}

#[test]
fn an_appimage_gets_its_own_desktop_file_and_a_plain_run_gets_the_steps() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    assert_eq!(
        standing_linux(&d, None),
        Standing::Unknown,
        "not installed: nothing to ask"
    );
    let none = apply_linux(&d, None);
    assert_eq!(none.outcome, "steps");
    assert!(
        !d.config_home.join("mimeapps.list").exists(),
        "nothing is written when it cannot work"
    );
    // a fixed path with forward slashes: only its text matters here, and the temporary folders of Windows hold backslashes that Exec quoting refuses
    let image = Path::new("/home/user/my apps/mzLab.AppImage");
    let a = apply_linux(&d, Some(image));
    assert_eq!(a.outcome, "done");
    let text = std::fs::read_to_string(d.data_home.join("applications/mzlab.desktop")).unwrap();
    assert_eq!(text, desktop_text(image.to_str().unwrap()));
    assert!(
        text.contains("Exec=\"")
            && text.contains("%F")
            && text.contains("application/x-thermo-raw;")
    );
    assert_eq!(standing_linux(&d, Some(image)), Standing::Default);
    // a path with a character the Exec quoting cannot hold is refused instead of written wrongly
    let t2 = tempfile::tempdir().unwrap();
    assert_eq!(
        apply_linux(&dirs(t2.path()), Some(Path::new("/x/a\"b.AppImage"))).outcome,
        "steps"
    );
}

#[test]
fn the_mime_definition_is_accepted_by_the_system_tool() {
    let Ok(_) = std::process::Command::new("update-mime-database")
        .arg("-v")
        .output()
    else {
        return; // no shared-mime-info here: the text is checked above
    };
    let t = tempfile::tempdir().unwrap();
    let pk = t.path().join("packages");
    std::fs::create_dir_all(&pk).unwrap();
    std::fs::write(pk.join("mzlab.xml"), mime_xml()).unwrap();
    let out = std::process::Command::new("update-mime-database")
        .arg(t.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let globs = std::fs::read_to_string(t.path().join("globs2")).unwrap();
    assert!(
        globs.contains("application/x-sciex-wiff-scan:*.wiff.scan")
            && globs.contains("application/x-mzml:*.mzml"),
        "{globs}"
    );
    let magic = std::fs::read(t.path().join("magic")).unwrap();
    assert!(
        magic.windows(8).any(|w| w == b"\x01\xa1F\0i\0n\0"),
        "the Thermo header is in the compiled magic"
    );
}

#[test]
fn the_folder_of_the_mounted_appimage_is_not_an_installed_program() {
    let dirs = ["/tmp/.mount_mzLabX/usr/share", "/usr/share"].map(Into::into);
    let left = outside(dirs.to_vec(), Some(Path::new("/tmp/.mount_mzLabX")));
    assert_eq!(left, [Path::new("/usr/share")]);
    assert_eq!(
        outside(dirs.to_vec(), None).len(),
        2,
        "a package looks at all"
    );
}

#[test]
fn yes_again_from_a_moved_appimage_points_the_desktop_file_at_it() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    let (old, new) = (
        Path::new("/a/mzLab-1.AppImage"),
        Path::new("/b/mzLab-2.AppImage"),
    );
    assert_eq!(apply_linux(&d, Some(old)).outcome, "done");
    assert_eq!(
        standing_linux(&d, Some(new)),
        Standing::Other,
        "another file"
    );
    assert_eq!(apply_linux(&d, Some(new)).outcome, "done");
    let own = d.data_home.join("applications/mzlab.desktop");
    let text = || std::fs::read_to_string(&own).unwrap();
    assert_eq!(text(), desktop_text("/b/mzLab-2.AppImage"));
    assert_eq!(standing_linux(&d, Some(new)), Standing::Default);
}

#[test]
fn the_desktop_file_follows_only_when_the_old_appimage_is_gone_and_the_file_is_ours() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    let new = Path::new("/b/mzLab-2.AppImage");
    assert!(!follow_appimage(&d, new), "never written before Yes");
    let old = t.path().join("old.AppImage");
    // a temporary folder of Windows holds backslashes, which Exec quoting refuses: nothing to follow there
    if apply_linux(&d, Some(&old)).outcome != "done" {
        return;
    }
    let own = d.data_home.join("applications/mzlab.desktop");
    std::fs::write(&old, b"x").unwrap();
    assert!(!follow_appimage(&d, new), "the old one still works");
    std::fs::remove_file(&old).unwrap();
    assert!(follow_appimage(&d, new));
    let text = std::fs::read_to_string(&own).unwrap();
    assert_eq!(text, desktop_text("/b/mzLab-2.AppImage"));
    std::fs::write(&own, "[Desktop Entry]\nExec=\"/gone/mzlab\" %F\n").unwrap();
    assert!(!follow_appimage(&d, new), "a file made by the user stays");
}

/// The menu and the dock show the icon of the app, also after a Yes given to a version that wrote none.
#[test]
fn the_desktop_file_of_an_appimage_has_its_icon() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    let image = Path::new("/b/mzLab.AppImage");
    assert_eq!(apply_linux(&d, Some(image)).outcome, "done");
    let own = d.data_home.join("applications/mzlab.desktop");
    let text = std::fs::read_to_string(&own).unwrap();
    let line = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).unwrap();
    let icon = format!("icons/hicolor/128x128/apps/{}.png", line("Icon="));
    assert!(d.data_home.join(icon).is_file());
    let before: String = text
        .lines()
        .filter(|l| !l.starts_with("Icon=") && !l.starts_with("StartupWMClass="))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&own, &before).unwrap();
    assert_eq!(standing_linux(&d, Some(image)), Standing::Default);
    assert!(follow_appimage(&d, image), "the older file gets the icon");
    assert_eq!(std::fs::read_to_string(&own).unwrap(), text);
}

/// The `.deb` defines the types its `.desktop` file claims: without a definition the system sees an mzML as plain XML and opens another program.
#[test]
fn the_package_defines_every_type_it_claims() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let conf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("tauri.conf.json")).unwrap())
            .unwrap();
    let file =
        conf["bundle"]["linux"]["deb"]["files"]["/usr/share/mime/packages/mzlab.xml"].as_str();
    let xml = std::fs::read_to_string(dir.join(file.expect("the package installs it"))).unwrap();
    for a in conf["bundle"]["fileAssociations"].as_array().unwrap() {
        let (ext, mime) = (
            a["ext"][0].as_str().unwrap(),
            a["mimeType"].as_str().unwrap(),
        );
        if ext == "cdf" {
            continue; // the system already defines netCDF
        }
        let kind = xml.split(&format!("<mime-type type=\"{mime}\">")).nth(1);
        let kind = kind.unwrap_or_else(|| panic!("{mime} is not defined"));
        let kind = kind.split("</mime-type>").next().unwrap();
        let name = if ext == "scan" { "wiff.scan" } else { ext };
        assert!(
            kind.contains(&format!("<glob pattern=\"*.{name}\"/>")),
            "{kind}"
        );
        assert_eq!(kind.contains("<magic"), ext == "raw", "{mime}");
    }
    let rule = KINDS.iter().find_map(|k| k.magic).unwrap();
    assert!(
        xml.contains(rule),
        "the Thermo header is the one of assoc.rs"
    );
}
