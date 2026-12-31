//! The real Launch Services with two invented programs, registered and removed here, only on a Mac of the CI: elsewhere macOS asks the person at the
//! computer which of the two shall open the invented type. Like mzLab they declare no type, so the system gives the invented extension a made-up one
//! (`dyn.…`), which must still be settable. From macOS 26.4 a change waits for the user, so there the test proves that the system takes the request.

use super::*;
use std::io::Write;
use std::path::PathBuf;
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

/// A program that opens `exts`. Beside the test program: Launch Services may leave out the temporary folders.
fn app(id: &str, exts: &[String]) -> App {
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

#[test]
fn a_type_that_nobody_declares_goes_to_a_program_and_to_another() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let mut exts = vec!["mzlabcheck".to_string()];
    exts.extend(KINDS.iter().map(Kind::ext));
    let one = app(ONE, &exts);
    let uti = uti_of("mzlabcheck").unwrap();
    assert!(uti.starts_with("dyn."), "{uti}");
    // Launch Services takes a new program in on its own time
    for _ in 0..100 {
        if handler_of(&uti).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(name_of(ONE).as_deref(), Some(ONE));
    // every switch of the window: the system takes the request for the type of each kind
    let refused: Vec<_> = KINDS
        .iter()
        .filter(|k| offered("mac", k))
        .map(|k| (k.label, uti_of(&k.ext())))
        .filter(|(_, u)| !u.as_ref().is_some_and(|u| set_handler(u, ONE)))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
    // straight to the log: which kinds another program of a new Mac opens
    let others: Vec<_> = seen(ONE)
        .into_iter()
        .zip(&KINDS)
        .filter(|(s, _)| !s.ours)
        .map(|(s, k)| (k.label, s.by, uti_of(&k.ext())))
        .collect();
    let _ = writeln!(std::io::stderr(), "assoc_mac: not free: {others:?}");

    let two = app(TWO, &exts[..1]);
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
