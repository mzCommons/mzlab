//! «Open these files with mzLab» for each system: what Yes does and how to tell whether it is already so. Linux: user files (`assoc.rs`). macOS: Launch Services
//! for the types nobody else declares (`assoc_mac.rs`). Windows: the system forbids a program to set itself, so the Settings page of default apps is opened
//! and the user confirms there.

use crate::assoc::{Applied, Standing};

#[cfg(target_os = "linux")]
pub fn apply(_app_id: &str) -> Applied {
    let Some(d) = crate::assoc::Dirs::from_env() else {
        return Applied::steps("no home folder");
    };
    crate::assoc::apply_linux(&d, appimage().as_deref())
}

/// The AppImage this program runs from (set by its runtime), none for a package or a plain binary.
#[cfg(target_os = "linux")]
fn appimage() -> Option<std::path::PathBuf> {
    std::env::var_os("APPIMAGE").map(std::path::PathBuf::from)
}

/// At a start after Yes: the `.desktop` of an AppImage that is gone follows the one now running.
pub fn follow() {
    #[cfg(target_os = "linux")]
    if let (Some(d), Some(image)) = (crate::assoc::Dirs::from_env(), appimage()) {
        crate::assoc::follow_appimage(&d, &image);
    }
}

#[cfg(target_os = "linux")]
pub fn standing(_app_id: &str) -> Standing {
    crate::assoc::Dirs::from_env().map_or(Standing::Unknown, |d| {
        crate::assoc::standing_linux(&d, appimage().as_deref())
    })
}

#[cfg(target_os = "macos")]
pub fn apply(app_id: &str) -> Applied {
    use crate::assoc::KINDS;
    let mut a = Applied::default();
    for k in &KINDS {
        let set = crate::assoc_mac::uti_of(k.ext)
            .is_some_and(|u| u.starts_with("dyn.") && crate::assoc_mac::set_handler(&u, app_id));
        if set { &mut a.done } else { &mut a.skipped }.push(k.label.to_string());
    }
    a.outcome = match (a.done.is_empty(), a.skipped.is_empty()) {
        (false, true) => "done",
        (false, false) => "partial",
        _ => "steps",
    };
    a
}

/// Only the kinds nobody else declares count: when mzLab holds all of them it is the default; when every kind is claimed by another program there is nothing to ask.
#[cfg(target_os = "macos")]
pub fn standing(app_id: &str) -> Standing {
    let mine: Vec<Option<String>> = crate::assoc::KINDS
        .iter()
        .filter_map(|k| crate::assoc_mac::uti_of(k.ext))
        .filter(|u| u.starts_with("dyn."))
        .map(|u| crate::assoc_mac::handler_of(&u))
        .collect();
    if mine.is_empty() {
        Standing::Unknown
    } else if mine
        .iter()
        .all(|h| h.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(app_id)))
    {
        Standing::Default
    } else {
        Standing::Other
    }
}

#[cfg(windows)]
pub fn apply(_app_id: &str) -> Applied {
    match std::process::Command::new("explorer.exe")
        .arg("ms-settings:defaultapps")
        .spawn()
    {
        Ok(_) => Applied {
            outcome: "settings",
            ..Default::default()
        },
        Err(e) => Applied::steps(e.to_string()),
    }
}

#[cfg(windows)]
pub fn standing(_app_id: &str) -> Standing {
    Standing::Unknown
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn apply(_app_id: &str) -> Applied {
    Applied::steps("this system has no supported way")
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn standing(_app_id: &str) -> Standing {
    Standing::Unknown
}
