//! macOS install and rollback that keep the `.app` directory itself: only `Contents/` is exchanged inside it. The Dock follows a bundle by its
//! file ID, so swapping the whole `.app` (what the updater plugin does) leaves the icon kept in the Dock on a folder that is deleted, and the
//! new version gets a second icon. Here the bundle's path and file ID never change. Pure file logic, tested on a fake `.app` tree.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

const CONTENTS: &str = "Contents";
const OLD: &str = "Contents.old";

/// `CFBundleIdentifier` of a bundle (XML `Info.plist`, as the Tauri bundler writes it).
pub fn bundle_identifier(app: &Path) -> Option<String> {
    let text = fs::read_to_string(app.join(CONTENTS).join("Info.plist")).ok()?;
    let after = text.split_once("<key>CFBundleIdentifier</key>")?.1;
    let value = after.split_once("<string>")?.1.split_once("</string>")?.0;
    Some(value.trim().to_string())
}

/// Device and inode of a folder: what the Dock tracks. `None` where the system has none.
pub fn dir_id(p: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        None
    }
}

/// A scratch folder on the same volume as the unit (an exchange or rename works within one volume); removed on drop.
pub struct Staging(PathBuf);

impl Staging {
    pub fn new(unit: &Path) -> io::Result<Staging> {
        let dev = dir_id(unit).map(|(d, _)| d);
        let name = format!(
            "mzlab-update-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0)
        );
        let parents = [
            Some(std::env::temp_dir()),
            unit.parent().map(Path::to_path_buf),
        ];
        for p in parents.into_iter().flatten() {
            if dev.is_none_or(|d| dir_id(&p).is_some_and(|(pd, _)| pd == d)) {
                let dir = p.join(&name);
                if fs::create_dir(&dir).is_ok() {
                    return Ok(Staging(dir));
                }
            }
        }
        Err(io::Error::other(
            "no scratch folder on the volume of the app",
        ))
    }
    /// A scratch folder inside `parent`.
    fn in_folder(parent: &Path) -> io::Result<Staging> {
        let dir = parent.join(format!(".mzlab-update-{}", std::process::id()));
        fs::create_dir(&dir)?;
        Ok(Staging(dir))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // An unsuccessful rollback may have left the only usable copy here.
        if matches!(self.0.join(OLD).try_exists(), Ok(false)) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// The archive holds an entry an update never has: it is not installed by any route (the updater plugin would unpack it with no such check).
#[derive(Debug)]
struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "update archive refused: {}", self.0)
    }
}

impl std::error::Error for Refused {}

fn refuse(why: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, Refused(why))
}

fn refused(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|x| x.is::<Refused>())
}

/// Unpacks `Mac.app.tar.gz` into `dest`, dropping the top folder (`mzLab.app/`), so `dest` is the bundle root. Only folders and plain files whose path stays in
/// `dest` are taken: the bundle holds nothing else, and a link would send the entries after it elsewhere on the disk.
pub fn unpack(bytes: &[u8], dest: &Path) -> io::Result<()> {
    let gz = flate2::read::GzDecoder::new(bytes);
    let mut ar = tar::Archive::new(gz);
    for entry in ar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let mut rel = PathBuf::new();
        for c in path.components().skip(1) {
            match c {
                Component::Normal(n) => rel.push(n),
                _ => {
                    return Err(refuse(format!(
                        "the path {} leaves the app",
                        path.display()
                    )))
                }
            }
        }
        let kind = entry.header().entry_type();
        // a file with holes is a plain file too: the archiver may store it in the sparse form
        if !(kind.is_file() || kind.is_gnu_sparse() || kind.is_dir()) {
            return Err(refuse(format!(
                "{} is neither a file nor a folder ({kind:?})",
                path.display()
            )));
        }
        if rel.as_os_str().is_empty() {
            continue;
        }
        let to = dest.join(rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        entry.unpack(&to)?;
    }
    Ok(())
}

/// Exchanges two paths in one step (`renamex_np` on macOS, `renameat2` on Linux); `Unsupported` where the system or the volume cannot.
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
        let (a, b) = (c(a)?, c(b)?);
        #[cfg(target_os = "macos")]
        // SAFETY: both are valid NUL-terminated paths that live through the call
        let r = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) };
        #[cfg(target_os = "linux")]
        // SAFETY: both are valid NUL-terminated paths that live through the call; RENAME_EXCHANGE is 2
        let r = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                a.as_ptr(),
                libc::AT_FDCWD,
                b.as_ptr(),
                2,
            ) as i32
        };
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let r = {
            let _ = (&a, &b);
            return Err(io::Error::from(io::ErrorKind::Unsupported));
        };
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        return if r == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        };
    }
    #[cfg(not(unix))]
    {
        let _ = (a, b);
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// Puts `staged/Contents` in place of `unit/Contents`; the old contents end up in `staged` (`Contents`, or `Contents.old` after the fallback).
/// Atomic where the volume can exchange; else two renames, the first undone if the second fails. The `.app` folder itself is never touched.
fn swap_contents(unit: &Path, staged: &Path) -> io::Result<()> {
    swap_with(unit, staged, exchange)?;
    let _ = fs::remove_dir_all(staged.join(OLD));
    Ok(())
}

fn swap_with(unit: &Path, staged: &Path, ex: fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    swap_using(unit, staged, ex, |a, b| fs::rename(a, b))
}

fn swap_using(
    unit: &Path,
    staged: &Path,
    ex: fn(&Path, &Path) -> io::Result<()>,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let (cur, new) = (unit.join(CONTENTS), staged.join(CONTENTS));
    match ex(&cur, &new) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(e),
        Err(_) => {
            let old = staged.join(OLD);
            rename(&cur, &old)?;
            if let Err(e) = rename(&new, &cur) {
                if let Err(undo) = rename(&old, &cur) {
                    return Err(io::Error::new(
                        e.kind(),
                        format!(
                            "Install failed ({e}), rollback failed ({undo}). Recover from {}",
                            old.display()
                        ),
                    ));
                }
                return Err(e);
            }
        }
    }
    // a new modification time makes Finder and LaunchServices read the bundle again
    if let Ok(f) = fs::File::open(unit) {
        let _ = f.set_modified(SystemTime::now());
    }
    Ok(())
}

/// Installs the `Mac.app.tar.gz` of an update into the `.app` at `unit`, keeping that folder. `note` receives one line per fact (for the
/// update log). A failed rollback reports the retained backup path.
pub fn install(unit: &Path, bytes: &[u8], note: &mut dyn FnMut(&str)) -> io::Result<()> {
    let stage = Staging::new(unit)?;
    unpack(bytes, stage.path())?;
    let top: Vec<_> = fs::read_dir(stage.path())?
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .collect();
    if top.len() != 1 || top[0] != CONTENTS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the new bundle is not just Contents/",
        ));
    }
    let (now, then) = (bundle_identifier(unit), bundle_identifier(stage.path()));
    note(&format!(
        "bundle id {now:?} -> {then:?}, folder id {:?}",
        dir_id(unit)
    ));
    if now.is_some() && then.is_some() && now != then {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the bundle identifier changed",
        ));
    }
    swap_contents(unit, stage.path())?;
    note(&format!(
        "contents swapped in place, folder id {:?}",
        dir_id(unit)
    ));
    Ok(())
}

/// Puts the app of `Mac.app.tar.gz` where there is none yet (`dest`, in the Applications folder); over an app already there it is `install`.
pub fn install_new(dest: &Path, bytes: &[u8], note: &mut dyn FnMut(&str)) -> io::Result<()> {
    if is_bundle(dest) {
        return install(dest, bytes, note);
    }
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::other("no folder for the app"))?;
    fs::create_dir_all(parent)?;
    let stage = Staging::in_folder(parent)?;
    let app = stage.path().join("app");
    fs::create_dir(&app)?;
    unpack(bytes, &app)?;
    if bundle_identifier(&app).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the archive holds no app",
        ));
    }
    fs::rename(&app, dest)?;
    note(&format!("new app in {}", parent.display()));
    Ok(())
}

/// `install` with its notes and failure written to the update log in `dir`; `Ok(false)` = nothing was swapped, the plugin's install follows. `Err` = the archive
/// was refused: nothing was swapped and nothing may install it.
pub fn try_install(dir: &Path, unit: &Path, bytes: &[u8]) -> Result<bool, String> {
    if !is_bundle(unit) {
        return Ok(false);
    }
    match install(unit, bytes, &mut |l| {
        crate::selfupdate::log(dir, &format!("mac install: {l}"))
    }) {
        Ok(()) => Ok(true),
        Err(e) if refused(&e) => Err(e.to_string()),
        Err(e) => {
            crate::selfupdate::log(
                dir,
                &format!("mac install in place failed ({e}): the updater plugin installs"),
            );
            Ok(false)
        }
    }
}

/// Puts the copy `backup` (a whole `.app`) back inside `unit` by exchanging `Contents/` as `install` does; failed rollback retains the previous contents.
pub fn restore(unit: &Path, backup: &Path) -> io::Result<()> {
    let stage = Staging::new(unit)?;
    crate::selfupdate::copy_all(&backup.join(CONTENTS), &stage.path().join(CONTENTS))?;
    swap_contents(unit, stage.path())
}

/// Whether `p` looks like a bundle this module can work in (a folder named `*.app` with `Contents/`).
pub fn is_bundle(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "app") && p.join(CONTENTS).is_dir()
}

#[cfg(test)]
#[path = "selfupdate_swap_tests.rs"]
mod tests;
