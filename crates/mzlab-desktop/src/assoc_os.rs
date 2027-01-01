//! «Open data files with mzLab» on the system the app runs on: who opens each kind now, turning kinds on and off, the Settings page of Windows.
//! The work is in `assoc_linux.rs`, `assoc_mac.rs` and `assoc_win.rs`.

use crate::assoc::{Kind, Seen, KINDS};
use std::collections::BTreeMap;

/// The name the page uses for its texts.
pub const SYSTEM: &str = if cfg!(windows) {
    "win"
} else if cfg!(target_os = "macos") {
    "mac"
} else {
    "linux"
};

/// The AppImage this program runs from (set by its runtime), none for a package or a plain binary.
#[cfg(target_os = "linux")]
fn appimage() -> Option<std::path::PathBuf> {
    std::env::var_os("APPIMAGE").map(std::path::PathBuf::from)
}

/// At a start after a choice: the `.desktop` of an AppImage that is gone follows the one now running. Not for a portable copy.
pub fn follow() {
    #[cfg(target_os = "linux")]
    if let (Some(d), Some(image)) = (crate::assoc_linux::Dirs::from_env(), appimage()) {
        crate::assoc_linux::follow_at_start(&d, &image, crate::portable::active().is_some());
    }
}

/// Who opens each of `KINDS` now; an error when this copy cannot be the program of a type.
#[allow(unused_variables)]
pub fn seen(app_id: &str) -> Result<Vec<Seen>, String> {
    #[cfg(target_os = "linux")]
    return crate::assoc_linux::seen(
        &crate::assoc_linux::Dirs::from_env().ok_or("no home folder")?,
        appimage().as_deref(),
    );
    #[cfg(target_os = "macos")]
    return Ok(crate::assoc_mac::seen(app_id));
    #[cfg(windows)]
    return crate::assoc_win::seen();
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Err("this system has no supported way".into())
}

/// Turns `kinds` on or off; a kind that is already so is left alone. `before` (kept in `config.json`): the programs that had the types; Windows keeps them in its registry.
#[allow(unused_variables)]
pub fn set(
    app_id: &str,
    kinds: &[&Kind],
    on: bool,
    before: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let now = seen(app_id)?;
    let change: Vec<&Kind> = kinds
        .iter()
        .filter(|k| {
            KINDS
                .iter()
                .zip(&now)
                .any(|(a, s)| a == **k && s.ours != on)
        })
        .copied()
        .collect();
    let kinds = change.as_slice();
    #[cfg(target_os = "linux")]
    return crate::assoc_linux::set(
        &crate::assoc_linux::Dirs::from_env().ok_or("no home folder")?,
        appimage().as_deref(),
        kinds,
        on,
        before,
    );
    #[cfg(target_os = "macos")]
    {
        crate::assoc_mac::set(app_id, kinds, on, before);
        Ok(())
    }
    #[cfg(windows)]
    return crate::assoc_win::set(kinds, on);
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Err("this system has no supported way".into())
}

/// Windows: the page of mzLab in the default apps. The other systems need none.
pub fn open_settings() -> Result<(), String> {
    #[cfg(windows)]
    return crate::assoc_win::open_settings();
    #[cfg(not(windows))]
    Ok(())
}
