//! The real Launch Services with two invented programs, registered and removed here. On a Mac of the CI the first declares the types of the real `Info.plist`,
//! and must open every kind that no other program opens; any other Mac sees only an invented type. From macOS 26.4 a change waits for the user, so there the
//! test proves that the system takes the request, not that it carries it out.

use super::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const ONE: &str = "test.mzlabcheck.one";
const TWO: &str = "test.mzlabcheck.two";
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

struct App(PathBuf);

impl Drop for App {
    fn drop(&mut self) {
        let _ = Command::new(LSREGISTER).arg("-u").arg(&self.0).status();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A program that declares `types` and opens `exts`. Beside the test program: Launch Services may leave out the temporary folders.
fn app(id: &str, types: &str, exts: &[String]) -> App {
    let me = std::env::current_exe().unwrap();
    let dir = me.with_file_name(format!("{id}.app"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Contents/MacOS")).unwrap();
    std::fs::hard_link(&me, dir.join("Contents/MacOS/run")).unwrap();
    let exts: String = exts
        .iter()
        .map(|e| format!("<string>{e}</string>"))
        .collect();
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>{id}</string>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>UTImportedTypeDeclarations</key><array>{types}</array>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeExtensions</key><array>{exts}</array>
<key>CFBundleTypeName</key><string>check</string>
<key>CFBundleTypeRole</key><string>Viewer</string>
<key>LSHandlerRank</key><string>Default</string>
</dict></array>
</dict></plist>"#
    );
    std::fs::write(dir.join("Contents/Info.plist"), plist).unwrap();
    let done = Command::new(LSREGISTER)
        .arg("-f")
        .arg(&dir)
        .status()
        .unwrap();
    assert!(done.success(), "lsregister {id}: {done}");
    App(dir)
}

fn declared() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Info.plist");
    let text = std::fs::read_to_string(file).unwrap();
    let from = text
        .split_once("<key>UTImportedTypeDeclarations</key>")
        .unwrap()
        .1;
    let from = from.split_once("<array>").unwrap().1;
    from.split_once("\n  </array>").unwrap().0.to_string()
}

#[test]
fn a_declared_type_goes_to_a_program_and_to_another() {
    let ci = std::env::var_os("GITHUB_ACTIONS").is_some();
    let invented = "<dict><key>UTTypeIdentifier</key><string>test.mzlabcheck.data</string><key>UTTypeConformsTo</key><array><string>public.data</string></array>\
        <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>mzlabcheck</string></array></dict></dict>"
        .to_string();
    let mut types = invented.clone();
    let mut exts = vec!["mzlabcheck".to_string()];
    if ci {
        types += &declared();
        exts.extend(KINDS.iter().map(Kind::ext));
    }
    let one = app(ONE, &types, &exts);
    // Launch Services takes the declarations in on its own time
    let known =
        |e: &String| uti_of(e).is_some_and(|u| !u.starts_with("dyn.") && handler_of(&u).is_some());
    for _ in 0..100 {
        if exts.iter().all(known) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let types: Vec<_> = exts.iter().map(|e| (e, uti_of(e))).collect();
    assert!(exts.iter().all(known), "{types:?}");
    assert_eq!(name_of(ONE).as_deref(), Some(ONE));
    if ci {
        let others: Vec<_> = seen(ONE)
            .into_iter()
            .zip(&KINDS)
            .filter(|(s, _)| !s.ours)
            .map(|(s, k)| (k.label, s.by, uti_of(&k.ext())))
            .collect();
        // straight to the log: which kinds another program of a new Mac opens
        let _ = writeln!(std::io::stderr(), "assoc_mac: not free: {others:?}");
        assert!(others.iter().all(|o| o.1.is_some()), "{others:?}");
        assert!(!others.iter().any(|o| [".mzML", ".wiff"].contains(&o.0)));
    }

    let uti = uti_of("mzlabcheck").unwrap();
    let two = app(TWO, &invented, &exts[..1]);
    let to = if handler_of(&uti).is_some_and(|h| h.eq_ignore_ascii_case(ONE)) {
        TWO
    } else {
        ONE
    };
    assert!(set_handler(&uti, to), "refused");
    settled(&[(uti.clone(), to.to_string())]);
    let now = handler_of(&uti).unwrap_or_default();
    assert!(now.eq_ignore_ascii_case(to) || asks_the_user(), "{now}");
    drop((one, two));
}

/// macOS 26.4 and later.
fn asks_the_user() -> bool {
    let out = Command::new("sw_vers").arg("-productVersion").output();
    let text = String::from_utf8(out.unwrap().stdout).unwrap();
    let mut n = text.trim().split('.').map(|p| p.parse::<u32>().unwrap());
    (n.next(), n.next()) >= (Some(26), Some(4))
}
