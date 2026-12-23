//! What this installation is, for `selfupdate_place` (feature `app`): the bundle, the disk and the folder of the program, asked of the system once per run.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use mzlab_desktop::selfupdate_place::{self as place, Facts, No, Place};
use tauri::utils::config::BundleType;

/// The bundle, AppImage or program that runs now: what the copy of this version is made from.
pub fn running() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        return place::bundle_of(&exe).map(Path::to_path_buf);
    }
    Some(appimage().unwrap_or(exe))
}

fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
}

/// `/Applications` where this user can write it, else the one of the user, made if missing (macOS).
fn applications() -> Option<PathBuf> {
    let all = PathBuf::from("/Applications");
    if place::can_write(&all) {
        return Some(all);
    }
    let own = PathBuf::from(std::env::var_os("HOME")?).join("Applications");
    std::fs::create_dir_all(&own).ok()?;
    place::can_write(&own).then_some(own)
}

fn facts() -> Option<Facts> {
    let unit = running()?;
    let folder = unit.parent()?;
    let macos = cfg!(target_os = "macos");
    let read_only = place::read_only(&unit);
    Some(Facts {
        macos,
        windows: cfg!(windows),
        kind: match tauri::utils::platform::bundle_type() {
            Some(BundleType::AppImage) => "appimage",
            Some(BundleType::Nsis) => "nsis",
            Some(BundleType::Deb) => "deb",
            _ => "",
        },
        exe: std::env::current_exe().ok()?,
        appimage: appimage(),
        portable: mzlab_desktop::portable::active().is_some(),
        read_only,
        // only `Contents/` changes in a Mac app, so its own folder counts
        writable: !read_only && place::can_write(if macos { &unit } else { folder }),
        applications: if macos && read_only {
            applications()
        } else {
            None
        },
    })
}

/// Where a new version goes, or why it cannot go anywhere.
pub fn here() -> Result<Place, No> {
    static HERE: OnceLock<Result<Place, No>> = OnceLock::new();
    HERE.get_or_init(|| facts().map_or(Err(No::Build), |f| place::place(&f)))
        .clone()
}

/// The app that macOS moved to a read-only place or that runs from a disk image carries the mark of a download: without this the copy could not start.
pub fn unquarantine(p: &Path) {
    if cfg!(target_os = "macos") {
        let _ = Command::new("/usr/bin/xattr")
            .args(["-dr", "com.apple.quarantine"])
            .arg(p)
            .status();
    }
}
