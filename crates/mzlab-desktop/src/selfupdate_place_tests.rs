use super::*;

fn mac(exe: &str) -> Facts {
    Facts {
        macos: true,
        exe: exe.into(),
        writable: true,
        applications: Some("/Users/<name>/Applications".into()),
        ..Facts::default()
    }
}

fn linux(kind: &'static str) -> Facts {
    Facts {
        kind,
        exe: "/usr/bin/mzlab".into(),
        appimage: (kind == "appimage").then(|| "/home/<name>/mzLab.AppImage".into()),
        writable: true,
        ..Facts::default()
    }
}

fn windows(kind: &'static str, portable: bool) -> Facts {
    Facts {
        windows: true,
        kind,
        exe: "mzlab.exe".into(),
        portable,
        writable: true,
        ..Facts::default()
    }
}

/// What the page and the closing app may do with a place: (alone, at close, hint).
fn terms(p: &Place) -> (bool, bool, &'static str) {
    (p.alone(), p.at_close(false), p.hint())
}

#[test]
fn an_installed_mac_app_updates_in_place() {
    // the bundler stamps nothing on a Mac app: the kind stays empty
    let p = place(&mac("/Applications/mzlab.app/Contents/MacOS/mzlab")).unwrap();
    assert_eq!(
        (p.unit.as_path(), p.way),
        (Path::new("/Applications/mzlab.app"), Way::InPlace)
    );
    assert_eq!(terms(&p), (true, true, ""));
    assert_eq!(p.target("aarch64"), None);
}

#[test]
fn a_mac_app_of_the_administrator_asks_for_the_password() {
    let f = Facts {
        writable: false,
        ..mac("/Applications/mzlab.app/Contents/MacOS/mzlab")
    };
    assert_eq!(terms(&place(&f).unwrap()), (false, false, "password"));
}

#[test]
fn a_mac_app_opened_from_its_disk_image_goes_to_applications() {
    let f = Facts {
        read_only: true,
        writable: false,
        ..mac("/Volumes/<disk>/mzlab.app/Contents/MacOS/mzlab")
    };
    let p = place(&f).unwrap();
    assert_eq!(
        (p.unit.as_path(), p.way),
        (Path::new("/Users/<name>/Applications/mzlab.app"), Way::Move)
    );
    assert_eq!(terms(&p), (false, false, "move"));
    assert_eq!(
        place(&Facts {
            applications: None,
            ..f.clone()
        }),
        Err(No::ReadOnly)
    );
    assert_eq!(
        place(&Facts {
            portable: true,
            ..f
        }),
        Err(No::ReadOnly),
        "a locked stick stays on the stick"
    );
}

#[test]
fn a_program_of_no_package_says_so() {
    for f in [
        mac("/src/target/debug/mzlab"),
        linux(""),
        windows("", false),
    ] {
        assert_eq!(place(&f), Err(No::Build), "{f:?}");
    }
    assert_eq!((No::Build.key(), No::ReadOnly.key()), ("build", "readonly"));
}

#[test]
fn the_appimage_updates_in_place_or_asks_or_cannot() {
    let f = linux("appimage");
    let p = place(&f).unwrap();
    assert_eq!(
        (p.unit.as_path(), p.way),
        (Path::new("/home/<name>/mzLab.AppImage"), Way::InPlace)
    );
    assert_eq!(terms(&p), (true, true, ""));
    assert!(
        !p.at_close(true),
        "a stick can be pulled out while the app closes"
    );
    assert_eq!(
        terms(
            &place(&Facts {
                writable: false,
                ..f.clone()
            })
            .unwrap()
        ),
        (false, false, "password")
    );
    assert_eq!(
        place(&Facts {
            read_only: true,
            ..f
        }),
        Err(No::ReadOnly)
    );
}

#[test]
fn the_deb_is_a_package_of_the_system() {
    let p = place(&linux("deb")).unwrap();
    assert_eq!(
        (p.way, p.target("x86_64").as_deref()),
        (Way::Package, Some("linux-x86_64-deb"))
    );
    assert_eq!(terms(&p), (false, false, "password"));
}

#[test]
fn windows_uses_the_installer_or_the_portable_zip() {
    let p = place(&windows("nsis", false)).unwrap();
    assert_eq!((p.way, p.target("x86_64")), (Way::InPlace, None));
    // the portable program is the same file as the installed one, stamp included
    for kind in ["", "nsis"] {
        let p = place(&windows(kind, true)).unwrap();
        assert_eq!(
            (p.way, p.target("x86_64").as_deref()),
            (Way::Zip, Some("windows-x86_64-portable"))
        );
        assert_eq!((p.alone(), p.at_close(true)), (true, false));
    }
    assert_eq!(
        place(&Facts {
            writable: false,
            ..windows("", true)
        }),
        Err(No::ReadOnly)
    );
}

#[test]
fn writing_is_tried_for_real() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(can_write(tmp.path()) && !can_write(&tmp.path().join("missing")));
    assert!(!read_only(tmp.path()) && !read_only(&tmp.path().join("missing")));
    assert_eq!(
        fs::read_dir(tmp.path()).unwrap().count(),
        0,
        "the trial file is gone"
    );
}

/// A zip with one stored entry.
fn zip(name: &str, data: &[u8]) -> Vec<u8> {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    let (n, len) = (name.len() as u16, data.len() as u32);
    let common = |v: &mut Vec<u8>| {
        for x in [0u16, 0, 0, 0] {
            v.extend(x.to_le_bytes()); // flags, method, time, date
        }
        for x in [crc.sum(), len, len] {
            v.extend(x.to_le_bytes());
        }
        v.extend(n.to_le_bytes());
        v.extend(0u16.to_le_bytes());
    };
    let mut z = b"PK\x03\x04\x14\x00".to_vec();
    common(&mut z);
    z.extend(name.as_bytes());
    z.extend(data);
    let at = z.len() as u32;
    z.extend(b"PK\x01\x02\x14\x00\x14\x00");
    common(&mut z);
    z.extend([0u8; 10]); // comment, disk, attributes
    z.extend(0u32.to_le_bytes());
    z.extend(name.as_bytes());
    let size = z.len() as u32 - at;
    z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    z.extend(size.to_le_bytes());
    z.extend(at.to_le_bytes());
    z.extend([0, 0]);
    z
}

#[test]
fn the_program_comes_out_of_the_portable_zip() {
    assert_eq!(program_of(zip(PROGRAM, b"MZ new")).unwrap(), b"MZ new");
    assert!(program_of(zip("mzLab/other.exe", b"MZ new")).is_err());
    assert!(program_of(zip(PROGRAM, b"text")).is_err());
    let mut bad = zip(PROGRAM, b"MZ new");
    let at = bad.windows(6).position(|w| w == b"MZ new").unwrap();
    bad[at + 3] ^= 1;
    assert!(program_of(bad).is_err(), "the CRC-32 of the zip is checked");
    assert!(program_of(b"no zip".to_vec()).is_err());
}

#[test]
fn a_staged_program_lies_beside_the_old_one() {
    let tmp = tempfile::tempdir().unwrap();
    let unit = tmp.path().join("mzlab.exe");
    fs::write(&unit, b"old").unwrap();
    let p = stage(&unit, b"new").unwrap();
    assert_eq!(p, tmp.path().join("mzlab.exe.new"));
    assert_eq!(
        (fs::read(&p).unwrap(), fs::read(&unit).unwrap()),
        (b"new".to_vec(), b"old".to_vec())
    );
    assert!(program_file(tmp.path(), b"#!/bin/sh").is_err());
    assert!(program_file(tmp.path(), b"\x7fELF...").is_ok());
}
