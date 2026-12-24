//! The steps of an update that need the password of the computer, asked by the system in its own window: `pkexec` on Linux, the administrator dialog of
//! macOS. The app never sees the password. Used for the `.deb`, for a program in a folder of the administrator, and to put the old version back there.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// `pkexec` ends with 126 when the user closes the question; 127 is a refusal or a missing agent.
fn told(code: Option<i32>, err: &str) -> io::Error {
    let last = err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    match code {
        Some(126) => io::Error::other("the password was not given"),
        Some(127) => io::Error::other(format!("the system did not ask for the password. {last}")),
        _ => io::Error::other(format!("the system could not install it. {last}")),
    }
}

fn pkexec(args: &[&std::ffi::OsStr]) -> io::Result<()> {
    let out = crate::sys_command::system("pkexec")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => io::Error::other(
                "this system has no way to ask for the password (pkexec is missing)",
            ),
            _ => e,
        })?;
    if out.status.success() {
        return Ok(());
    }
    Err(told(
        out.status.code(),
        &String::from_utf8_lossy(&out.stderr),
    ))
}

/// Installs a `.deb`. `apt-get` brings what a new version needs and `dpkg` alone does not; `--reinstall` and `--allow-downgrades` also cover a second try
/// after a return to the previous version.
pub fn install_deb(bytes: &[u8]) -> io::Result<()> {
    if !bytes.starts_with(b"!<arch>\ndebian") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a .deb package",
        ));
    }
    let dir = tempfile::Builder::new().prefix("mzlab-update-").tempdir()?;
    let p = dir.path().join("mzlab.deb");
    std::fs::write(&p, bytes)?;
    let apt = [
        "/usr/bin/apt-get",
        "install",
        "-y",
        "--reinstall",
        "--allow-downgrades",
        "-o",
        "DPkg::Lock::Timeout=60",
    ]; // the system may be updating itself: wait for it
    let dpkg = ["/usr/bin/dpkg", "-i"];
    let cmd: &[&str] = if Path::new(apt[0]).exists() {
        &apt
    } else {
        &dpkg
    };
    let mut args: Vec<&std::ffi::OsStr> = cmd.iter().map(std::ffi::OsStr::new).collect();
    args.push(p.as_os_str());
    pkexec(&args)
}

/// Writes the program `from` over `to`, a file of the administrator (Linux).
pub fn put_file(from: &Path, to: &Path) -> io::Result<()> {
    let head = ["/usr/bin/install", "-m", "755"];
    let mut args: Vec<&std::ffi::OsStr> = head.iter().map(std::ffi::OsStr::new).collect();
    args.extend([from.as_os_str(), to.as_os_str()]);
    pkexec(&args)
}

/// `'` around a path for the shell.
fn quoted(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"))
}

/// The AppleScript that puts the bundle `from` in place of `to`: the copy is made first, so a failure leaves the installed app whole.
fn bundle_script(from: &Path, to: &Path) -> String {
    let (from, to) = (quoted(from), quoted(to));
    let sh =
        format!("/usr/bin/ditto {from} {to}.back && /bin/rm -rf {to} && /bin/mv {to}.back {to}");
    let text = sh.replace('\\', r"\\").replace('"', "\\\"");
    format!("do shell script \"{text}\" with administrator privileges")
}

/// Puts the bundle `from` in place of `to`, an app of the administrator (macOS).
pub fn put_bundle(from: &Path, to: &Path) -> io::Result<()> {
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(bundle_script(from, to))
        .output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(told(None, &String::from_utf8_lossy(&out.stderr)))
}

/// The copy back in place of a program that this user cannot write.
pub fn restore(backup: &Path, unit: &Path) -> io::Result<()> {
    if cfg!(target_os = "macos") {
        put_bundle(backup, unit)
    } else if cfg!(target_os = "linux") {
        put_file(backup, unit)
    } else {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_quotes_stays_one_word() {
        let s = bundle_script(
            Path::new("/tmp/a b"),
            Path::new("/Applications/It's \"new\".app"),
        );
        assert!(s.starts_with("do shell script \"/usr/bin/ditto '/tmp/a b' '/Applications/It'\\\\''s \\\"new\\\".app'.back && "), "{s}");
        assert!(s.ends_with("\" with administrator privileges"));
    }

    #[test]
    fn the_reason_is_one_line() {
        assert_eq!(
            told(Some(126), "x").to_string(),
            "the password was not given"
        );
        assert!(told(Some(127), "a\nno agent\n\n")
            .to_string()
            .ends_with("no agent"));
        assert!(told(Some(100), "")
            .to_string()
            .starts_with("the system could not install it"));
    }

    #[test]
    fn only_a_package_is_handed_to_the_system() {
        assert!(install_deb(b"PK\x03\x04").is_err());
    }
}
