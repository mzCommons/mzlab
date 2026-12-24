//! Starts a program of the system (browser, file manager, `pkexec`, the tools that refresh the file types). An AppImage runs with variables that point at
//! its own libraries: a system program that inherits them loads the wrong ones and stops, so it gets the environment of the desktop back.

use std::process::Command;

/// `program`, ready for its arguments, without the variables of the AppImage this process may run in.
#[cfg(target_os = "linux")]
pub fn system(program: &str) -> Command {
    let mut c = Command::new(program);
    if let Some(dir) = std::env::var_os("APPDIR").filter(|d| !d.is_empty()) {
        for (k, v) in appimage::changes(std::env::vars_os(), dir.as_ref()) {
            match v {
                Some(v) => c.env(k, v),
                None => c.env_remove(k),
            };
        }
    }
    c
}

/// `program`, ready for its arguments: only an AppImage changes the environment.
#[cfg(not(target_os = "linux"))]
pub fn system(program: &str) -> Command {
    Command::new(program)
}

#[cfg(target_os = "linux")]
mod appimage {
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    /// Set by the start script or the runtime of the image, whatever their value.
    const ALWAYS: [&str; 7] = [
        "APPDIR",
        "APPIMAGE",
        "ARGV0",
        "OWD",
        "GTK_THEME",
        "LD_PRELOAD",
        "PYTHONDONTWRITEBYTECODE",
    ];

    /// What to change in `vars` for a program outside the image in `dir`: a new value, or None to remove the variable. A list keeps the entries of the user.
    pub(super) fn changes(
        vars: impl Iterator<Item = (OsString, OsString)>,
        dir: &Path,
    ) -> Vec<(OsString, Option<OsString>)> {
        // the start script writes the path with its links followed
        let dirs = [
            dir.to_path_buf(),
            dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()),
        ];
        vars.filter_map(|(k, v)| {
            if ALWAYS.iter().any(|a| k == *a) {
                return Some((k, None));
            }
            let left = outside(&v, &dirs)?;
            // the start script adds /usr/share: alone, it would hide the default list of the system
            let gone = left.is_empty() || (k == "XDG_DATA_DIRS" && only_usr_share(&left));
            Some((k, (!gone).then_some(left)))
        })
        .collect()
    }

    /// The entries of a `:` list that are not inside the image (empty ones, which mean the current folder, go too); None when none is inside.
    fn outside(v: &OsStr, dirs: &[PathBuf; 2]) -> Option<OsString> {
        let all = || v.as_bytes().split(|b| *b == b':').map(OsStr::from_bytes);
        let inside = |e: &OsStr| dirs.iter().any(|d| Path::new(e).starts_with(d));
        if !all().any(inside) {
            return None;
        }
        let left: Vec<&[u8]> = all()
            .filter(|e| !e.is_empty() && !inside(e))
            .map(OsStr::as_bytes)
            .collect();
        Some(OsString::from_vec(left.join(&b':')))
    }

    fn only_usr_share(v: &OsStr) -> bool {
        v.as_bytes()
            .split(|b| *b == b':')
            .all(|e| Path::new(OsStr::from_bytes(e)) == Path::new("/usr/share"))
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "sys_command_tests.rs"]
mod tests;
