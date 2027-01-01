//! «Open data files with mzLab» (`src/assoc.rs`, `src/assoc_linux.rs`): the kinds, the table of the page, the edit of `mimeapps.list` and the whole Linux work
//! in a temporary home. The registry of Windows and Launch Services of macOS have their tests beside the code.

use mzlab_desktop::assoc::{kinds_of, standing_of, table, Kind, Seen, Standing, KINDS};
use mzlab_desktop::assoc_linux::{
    default_of, desktop_text, find_desktop, follow_appimage, follow_at_start, outside, seen, set,
    set_defaults, Dirs, MIME_XML,
};
use std::collections::BTreeMap;
use std::path::Path;

fn dirs(root: &Path) -> Dirs {
    Dirs {
        config_home: root.join("config"),
        data_home: root.join("data"),
        data_dirs: vec![root.join("sys")],
    }
}

fn kinds(ids: &[&str]) -> Vec<&'static Kind> {
    kinds_of(&ids.iter().map(|i| i.to_string()).collect::<Vec<_>>())
}

/// How many kinds of the groups open with mzLab, and the programs that open the others.
fn on(d: &Dirs, image: Option<&Path>, group: &str) -> (usize, Vec<String>) {
    let t = table("linux", &seen(d, image).unwrap(), None);
    let g = t.groups.into_iter().find(|g| g.id == group).unwrap();
    (g.on, g.by)
}

fn program(d: &Dirs, file: &str, name: &str) {
    let apps = d.data_dirs[0].join("applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::write(apps.join(file), format!("[Desktop Entry]\nName={name}\n")).unwrap();
}

#[test]
fn the_kinds_are_the_ones_of_the_bundle_configuration() {
    let conf: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap(),
    )
    .unwrap();
    let list = conf["bundle"]["fileAssociations"].as_array().unwrap();
    for a in list {
        let ext = a["ext"][0].as_str().unwrap().to_ascii_lowercase();
        let kind = KINDS.iter().find(|k| k.ext() == ext);
        let left_out = ["meth", "cmbx", "cdf", "ket"].contains(&ext.as_str());
        assert_eq!(kind.is_none(), left_out, "{ext}: in a group of the page?");
        if let Some(k) = kind {
            assert_eq!(
                (a["mimeType"].as_str(), a["name"].as_str()),
                (Some(k.mime), Some(k.class))
            );
        }
    }
    assert_eq!(
        list.len(),
        KINDS.len() + 4,
        "a kind that no installer registers"
    );
}

/// A declared type sets aside the program the person chose for that extension, at the first start after an update and before any switch is touched.
#[test]
fn the_mac_bundle_declares_no_type_of_its_own() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let plist = std::fs::read_to_string(format!("{dir}/Info.plist")).unwrap();
    for key in ["UTImportedTypeDeclarations", "UTExportedTypeDeclarations"] {
        assert!(!plist.contains(&format!("<key>{key}</key>")), "{key}");
    }
    for conf in ["tauri.conf.json", "tauri.macos.conf.json"] {
        let text = std::fs::read_to_string(format!("{dir}/{conf}")).unwrap();
        for key in ["\"exportedType\"", "\"contentTypes\""] {
            assert!(!text.contains(key), "{conf}: {key}");
        }
    }
}

#[test]
fn a_mac_is_not_offered_the_type_it_gives_to_pictures() {
    let now = vec![Seen::default(); KINDS.len()];
    let has = |system| {
        let t = table(system, &now, None);
        t.groups.iter().any(|g| g.kinds.contains(&".jpf"))
    };
    assert!(!has("mac"));
    assert!(has("win") && has("linux"));
}

#[test]
fn the_table_counts_names_the_others_once_and_tells_what_is_left() {
    let mut now = vec![Seen::default(); KINDS.len()];
    assert_eq!(standing_of(Some(&now)), Standing::Other);
    assert_eq!(standing_of(None), Standing::Unknown);
    let other = Seen {
        ours: false,
        by: Some("Viewer".into()),
    };
    for (k, s) in KINDS.iter().zip(&mut now) {
        match k.label {
            ".wiff" | ".wiff.scan" => *s = other.clone(),
            ".t2d" => s.ours = true,
            _ => {}
        }
    }
    let asked = ["sciex".to_string()];
    let t = table("win", &now, Some((&asked, true)));
    let g = t.groups.iter().find(|g| g.id == "sciex").unwrap();
    assert_eq!(
        (g.on, g.kinds.len(), g.by.as_slice()),
        (1, 3, ["Viewer".to_string()].as_slice())
    );
    assert_eq!(t.left, [".wiff", ".wiff.scan"]);
    assert_eq!(table("win", &now, Some((&asked, false))).left, [".t2d"]);
    let ids: Vec<_> = t.groups.iter().map(|g| g.id).collect();
    assert_eq!(
        ids,
        ["open", "thermo", "sciex", "shimadzu", "bruker", "other"]
    );
    now.iter_mut().for_each(|s| s.ours = true);
    assert_eq!(standing_of(Some(&now)), Standing::Default);
}

#[test]
fn an_installed_package_takes_a_type_and_gives_it_back() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    assert!(seen(&d, None).is_err(), "not installed: nothing to choose");
    let mut before = BTreeMap::new();
    assert!(set(&d, None, &kinds(&["thermo"]), true, &mut before).is_err());
    assert!(
        !d.config_home.join("mimeapps.list").exists(),
        "nothing is written when it cannot work"
    );

    program(&d, "mzlab.desktop", "mzLab");
    program(&d, "other.desktop", "Other viewer");
    assert_eq!(find_desktop(&d).as_deref(), Some("mzlab.desktop"));
    // two programs claim .raw, and the system names the other one first; mzLab alone claims the .lcd
    std::fs::write(
        d.data_dirs[0].join("applications/mimeinfo.cache"),
        "[MIME Cache]\napplication/x-thermo-raw=gone.desktop;other.desktop;mzlab.desktop;\napplication/x-shimadzu-lcd=mzlab.desktop;\n",
    )
    .unwrap();
    assert_eq!(
        on(&d, None, "thermo"),
        (0, vec!["Other viewer".to_string()])
    );
    std::fs::write(
        d.data_dirs[0].join("applications/mimeapps.list"),
        "[Default Applications]\napplication/x-thermo-raw=other.desktop;\n",
    )
    .unwrap();
    assert_eq!(
        on(&d, None, "thermo"),
        (0, vec!["Other viewer".to_string()])
    );
    assert_eq!(on(&d, None, "shimadzu").0, 1);

    set(&d, None, &kinds(&["thermo", "sciex"]), true, &mut before).unwrap();
    assert_eq!((on(&d, None, "thermo").0, on(&d, None, "sciex").0), (1, 3));
    assert_eq!(before.get("raw").map(String::as_str), Some("other.desktop"));
    assert!(d.data_home.join("mime/packages/mzlab.xml").is_file());
    assert!(
        !d.data_home.join("applications/mzlab.desktop").exists(),
        "the package already has its file"
    );

    set(&d, None, &kinds(&["thermo", "sciex"]), false, &mut before).unwrap();
    assert_eq!(
        on(&d, None, "thermo"),
        (0, vec!["Other viewer".to_string()])
    );
    assert_eq!((on(&d, None, "sciex").0, before.len()), (0, 0));
}

#[test]
fn a_missing_first_choice_does_not_hide_the_installed_default() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    program(&d, "mzlab.desktop", "mzLab");
    program(&d, "viewer.desktop", "Viewer");
    std::fs::create_dir_all(&d.config_home).unwrap();
    let list = d.config_home.join("mimeapps.list");
    std::fs::write(
        &list,
        "[Default Applications]\napplication/x-mzml=gone.desktop;viewer.desktop;mzlab.desktop;\n",
    )
    .unwrap();
    assert_eq!(on(&d, None, "open"), (0, vec!["Viewer".to_string()]));

    let mut before = BTreeMap::new();
    let open = kinds(&["open"]);
    set(&d, None, &open, true, &mut before).unwrap();
    assert_eq!(
        before.get("mzml").map(String::as_str),
        Some("viewer.desktop")
    );
    set(&d, None, &open, false, &mut before).unwrap();
    let restored = std::fs::read_to_string(list).unwrap();
    assert_eq!(
        default_of(&restored, "application/x-mzml").as_deref(),
        Some("viewer.desktop")
    );
}

#[test]
fn an_appimage_claims_only_what_the_user_turned_on() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    // a fixed path with forward slashes: only its text matters here, and the temporary folders of Windows hold backslashes that Exec quoting refuses
    let image = Path::new("/home/user/my apps/mzLab.AppImage");
    let mut before = BTreeMap::new();
    assert_eq!(on(&d, Some(image), "open").0, 0);
    set(
        &d,
        Some(image),
        &kinds(&["thermo", "sciex"]),
        true,
        &mut before,
    )
    .unwrap();
    let own = d.data_home.join("applications/mzlab.desktop");
    let read = || std::fs::read_to_string(&own).unwrap();
    let mimes: Vec<_> = kinds(&["thermo", "sciex"]).iter().map(|k| k.mime).collect();
    assert_eq!(read(), desktop_text(image.to_str().unwrap(), &mimes));
    assert!(read().contains("Exec=\"") && read().contains("%F"));
    assert_eq!(
        (
            on(&d, Some(image), "thermo").0,
            on(&d, Some(image), "open").0
        ),
        (1, 0)
    );
    set(&d, Some(image), &kinds(&["sciex"]), false, &mut before).unwrap();
    assert_eq!(
        (
            on(&d, Some(image), "thermo").0,
            on(&d, Some(image), "sciex").0
        ),
        (1, 0)
    );
    assert!(!read().contains("sciex"));
    let types = d.data_home.join("mime/packages/mzlab.xml");
    assert!(types.is_file());
    set(&d, Some(image), &kinds(&["thermo"]), false, &mut before).unwrap();
    assert!(!types.exists(), "nothing is left on: no definition stays");
    // a path with a character the Exec quoting cannot hold is refused instead of written wrongly
    let t2 = tempfile::tempdir().unwrap();
    let bad = Path::new("/x/a\"b.AppImage");
    assert!(set(
        &dirs(t2.path()),
        Some(bad),
        &kinds(&["thermo"]),
        true,
        &mut before
    )
    .is_err());
}

#[test]
fn the_desktop_file_of_an_appimage_follows_only_when_the_old_one_is_gone_and_the_file_is_ours() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    let new = Path::new("/b/mzLab-2.AppImage");
    assert!(!follow_appimage(&d, new), "never written before a choice");
    let old = t.path().join("old.AppImage");
    let thermo = kinds(&["thermo"]);
    // a temporary folder of Windows holds backslashes, which Exec quoting refuses: nothing to follow there
    if set(&d, Some(&old), &thermo, true, &mut BTreeMap::new()).is_err() {
        return;
    }
    let own = d.data_home.join("applications/mzlab.desktop");
    std::fs::write(&old, b"x").unwrap();
    assert!(!follow_appimage(&d, new), "the old one still works");
    assert_eq!(
        on(&d, Some(new), "thermo").0,
        0,
        "the types open with the other copy"
    );
    std::fs::remove_file(&old).unwrap();
    let kept = std::fs::read_to_string(&own).unwrap();
    assert!(
        !follow_at_start(&d, new, true),
        "a portable copy leaves the computer's file"
    );
    assert_eq!(std::fs::read_to_string(&own).unwrap(), kept);
    assert!(follow_at_start(&d, new, false));
    let text = std::fs::read_to_string(&own).unwrap();
    assert_eq!(
        text,
        desktop_text("/b/mzLab-2.AppImage", &[thermo[0].mime]),
        "with the types it had"
    );
    assert_eq!(on(&d, Some(new), "thermo").0, 1);
    std::fs::write(&own, "[Desktop Entry]\nExec=\"/gone/mzlab\" %F\n").unwrap();
    assert!(!follow_appimage(&d, new), "a file made by the user stays");
}

/// The menu and the dock show the icon of the app, also after a choice made in a version that wrote none.
#[test]
fn the_desktop_file_of_an_appimage_has_its_icon() {
    let t = tempfile::tempdir().unwrap();
    let d = dirs(t.path());
    let image = Path::new("/b/mzLab.AppImage");
    set(
        &d,
        Some(image),
        &kinds(&["thermo"]),
        true,
        &mut BTreeMap::new(),
    )
    .unwrap();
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
    assert_eq!(on(&d, Some(image), "thermo").0, 1);
    assert!(follow_appimage(&d, image), "the older file gets the icon");
    assert_eq!(std::fs::read_to_string(&own).unwrap(), text);
}

#[test]
fn mimeapps_edit_keeps_the_rest_and_sets_each_type_once() {
    let before = "[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\napplication/x-mzml=old.desktop;\nimage/png=viewer.desktop;\n\n[Removed Associations]\nx/y=z.desktop;\n";
    let after = set_defaults(
        before,
        Some("mzlab.desktop"),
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
            Some("mzlab.desktop"),
            &["application/x-mzml", "application/x-sciex-wiff"]
        ),
        after,
        "a second run changes nothing"
    );
    // no file yet, and a file without the section
    assert_eq!(
        set_defaults("", Some("m.desktop"), &["a/b"]),
        "[Default Applications]\na/b=m.desktop;\n"
    );
    assert_eq!(
        set_defaults(
            "[Added Associations]\nc/d=e.desktop;\n",
            Some("m.desktop"),
            &["a/b"]
        ),
        "[Added Associations]\nc/d=e.desktop;\n\n[Default Applications]\na/b=m.desktop;\n"
    );
    // off: the choice goes, the rest stays, and no empty section appears
    let off = set_defaults(&after, None, &["application/x-mzml"]);
    assert_eq!(default_of(&off, "application/x-mzml"), None);
    assert_eq!(
        default_of(&off, "image/png").as_deref(),
        Some("viewer.desktop")
    );
    assert_eq!(set_defaults("", None, &["a/b"]).trim(), "");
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
    std::fs::write(pk.join("mzlab.xml"), MIME_XML).unwrap();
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
    assert_eq!(xml, MIME_XML, "an AppImage defines the same types");
}
