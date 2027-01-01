//! Portable mode (PORTABLE-DATA-DIR): with a `portable` marker file beside the program, or `MZLAB_PORTABLE=1`, settings, the recent
//! list, self-update files and the engine cache live in `data/` beside it, so a USB stick carries them. Pure rules, no window system.

use std::path::{Path, PathBuf};

/// Name of the marker file that turns portable mode on.
pub const MARKER: &str = "portable";
/// Folder beside the program with a fixed WebView2 runtime (optional, Windows).
pub const RUNTIME: &str = "webview2";
/// The program of that runtime.
const RUNTIME_EXE: &str = "msedgewebview2.exe";
/// Folder beside the program that holds everything in portable mode.
pub const DATA: &str = "data";

/// The folder that holds the program: the AppImage file's folder on Linux, the folder of the `.app` bundle on macOS, else the exe's folder.
pub fn home_of(exe: &Path, appimage: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = appimage.and_then(Path::parent) {
        return Some(dir.to_path_buf());
    }
    let dir = exe.parent()?;
    let mut up = dir.ancestors();
    let in_bundle = dir.ends_with("Contents/MacOS");
    // Contents/MacOS -> Contents -> Foo.app -> its folder
    if in_bundle {
        return up.nth(3).map(Path::to_path_buf);
    }
    Some(dir.to_path_buf())
}

/// The data folder in portable mode, `None` in the installed mode. `flag` is the value of `MZLAB_PORTABLE`: "1" forces it on, "0" off.
pub fn data_root(home: &Path, flag: Option<&str>) -> Option<PathBuf> {
    let on = match flag {
        Some("1") => true,
        Some("0") => false,
        _ => home.join(MARKER).is_file(),
    };
    on.then(|| home.join(DATA))
}

/// The portable data folder of this process, if any.
pub fn active() -> Option<PathBuf> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(detect).clone()
}

fn detect() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let home = real_home(&exe).or_else(|| home_of(&exe, appimage.as_deref()))?;
    data_root(&home, std::env::var("MZLAB_PORTABLE").ok().as_deref())
}

/// The folder of the bundle that macOS shows again, read-only, under a random path (App Translocation: an app with the download mark). `source` is what
/// that place mirrors: the bundle itself. Without this the marker beside it is not found and the settings go to the Mac in silence.
#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn home_of_mirror(exe: &Path, source: &Path) -> Option<PathBuf> {
    exe.components()
        .any(|c| c.as_os_str() == "AppTranslocation")
        .then_some(source)
        .filter(|s| s.is_absolute() && s.extension().is_some_and(|e| e == "app"))?
        .parent()
        .map(Path::to_path_buf)
}

#[cfg(target_os = "macos")]
fn real_home(exe: &Path) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(exe.as_os_str().as_bytes()).ok()?;
    let mut fs = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: a valid C string and room for one `statfs`, which is read only when the call says that it was filled; its names end with a zero
    let source = unsafe {
        if libc::statfs(c.as_ptr(), fs.as_mut_ptr()) != 0 {
            return None;
        }
        std::ffi::CStr::from_ptr(fs.assume_init_ref().f_mntfromname.as_ptr()).to_owned()
    };
    home_of_mirror(
        exe,
        Path::new(std::ffi::OsStr::from_bytes(source.as_bytes())),
    )
}

#[cfg(not(target_os = "macos"))]
fn real_home(_: &Path) -> Option<PathBuf> {
    None
}

/// Folder of a fixed WebView2 runtime beside the program (Windows PCs without the system one), only in portable mode.
pub fn runtime() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let home = home_of(&exe, None)?;
    data_root(&home, std::env::var("MZLAB_PORTABLE").ok().as_deref())?;
    runtime_in(&home)
}

/// The folder with `msedgewebview2.exe`: `webview2` itself or a folder inside it (the package of Microsoft unpacks into a folder of its own; the last by name
/// wins). `None` for a copy without the program, or on a network path, where a fixed runtime does not start: the web view of the PC is used then.
pub fn runtime_in(home: &Path) -> Option<PathBuf> {
    if on_network(&home.to_string_lossy()) {
        return None;
    }
    let top = home.join(RUNTIME);
    let has = |d: &PathBuf| d.join(RUNTIME_EXE).is_file();
    if has(&top) {
        return Some(top);
    }
    let inside = std::fs::read_dir(&top).ok()?.flatten().map(|e| e.path());
    inside.filter(has).max()
}

/// A path of another computer (`\\server\...`); `\\?\C:\...` is a local one.
fn on_network(path: &str) -> bool {
    match path.strip_prefix(r"\\?\") {
        Some(rest) => rest.starts_with(r"UNC\"),
        None => path.starts_with(r"\\"),
    }
}

/// The rights that Windows 10 wants on a fixed runtime from version 120 on (its page process runs in an app container): the two groups of
/// app packages may read the folder. A stick without rights (FAT, exFAT) refuses, which changes nothing. Done once for each place of the folder.
pub fn grant_args(runtime: &Path) -> Vec<std::ffi::OsString> {
    let mut a = vec![runtime.as_os_str().to_owned()];
    for group in ["*S-1-15-2-1", "*S-1-15-2-2"] {
        a.push("/grant".into());
        a.push(format!("{group}:(OI)(CI)(RX)").into());
    }
    a.extend(["/Q".into(), "/C".into()]);
    a
}

/// Gives the runtime its rights (`grant_args`), unless `data/webview2-rights` says that this place has them.
#[cfg(windows)]
pub fn grant_runtime(runtime: &Path) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let note = active().map(|d| d.join("webview2-rights"));
    let place = runtime.to_string_lossy();
    let known = note.as_ref().and_then(|n| std::fs::read_to_string(n).ok());
    if known.as_deref() == Some(&*place) {
        return;
    }
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let done = std::process::Command::new(Path::new(&root).join("System32").join("icacls.exe"))
        .args(grant_args(runtime))
        .creation_flags(NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if let (Ok(s), Some(n)) = (done, note) {
        if s.success()
            && n.parent()
                .is_some_and(|d| std::fs::create_dir_all(d).is_ok())
        {
            let _ = std::fs::write(n, &*place);
        }
    }
}

/// Where the settings go: the portable folder (made on the way) or the system's one given by `system`.
pub fn settings_dir(system: Option<PathBuf>) -> Option<PathBuf> {
    static SETTINGS: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    settings(&SETTINGS, active(), system)
}

fn settings(
    choice: &std::sync::OnceLock<Option<PathBuf>>,
    root: Option<PathBuf>,
    system: Option<PathBuf>,
) -> Option<PathBuf> {
    let selected = choice.get_or_init(|| pick(root, None, |d| std::fs::create_dir_all(d).is_ok()));
    match selected {
        Some(dir) => dir.is_dir().then(|| dir.clone()),
        None => system,
    }
}

/// A desktop session needs a persistent folder. Leaving the store unconfigured
/// would redirect the notebook and files to the temporary directory.
pub fn session_dir(settings: Option<PathBuf>) -> Option<PathBuf> {
    let dir = settings?.join("sessione");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[test]
fn a_blocked_session_never_falls_back_to_temporary_storage() {
    let root = tempfile::tempdir().unwrap();
    let settings = root.path().join("settings");
    assert_eq!(session_dir(None), None);
    std::fs::write(&settings, b"blocked").unwrap();
    assert_eq!(session_dir(Some(settings.clone())), None);
    std::fs::remove_file(&settings).unwrap();
    let expected = settings.join("sessione");
    assert_eq!(session_dir(Some(settings.clone())), Some(expected.clone()));
    let notebook = expected.join("kv.json");
    std::fs::write(&notebook, b"{}").unwrap();
    assert_eq!(session_dir(Some(settings)), Some(expected));
    assert_eq!(std::fs::read(notebook).unwrap(), b"{}");
}

/// Where the engine cache goes: `cache/` inside the portable folder, else the system's cache folder.
pub fn cache_dir(system: Option<PathBuf>) -> Option<PathBuf> {
    pick(active().map(|d| d.join("cache")), system, |d| {
        std::fs::create_dir_all(d).is_ok()
    })
}

fn pick(
    portable: Option<PathBuf>,
    system: Option<PathBuf>,
    make: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    match portable {
        // a stick that cannot be written (read-only) must not send the settings to the PC: say nothing, use the system folder
        Some(d) if make(&d) => Some(d),
        _ => system,
    }
}

#[cfg(test)]
#[path = "portable_tests.rs"]
mod tests;
