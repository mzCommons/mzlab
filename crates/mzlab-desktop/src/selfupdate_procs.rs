//! The processes of the self-update (feature `app`): the old copy started as the watcher of an install or as the guard of a version the user started, and what
//! the two do to the new one (start, stop, put the old version back). The decisions are in `mzlab_desktop::selfupdate`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use mzlab_desktop::selfupdate::{self, Runner, Trial};
use mzlab_desktop::selfupdate_admin as admin;

/// The pipe to the watcher: it stays open while this process lives, so the watcher sees the old version end.
static WATCHER: Mutex<Option<(Child, ChildStdin)>> = Mutex::new(None);

fn exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "mzlab".into())
}

pub(crate) fn start_watcher(d: &Path, t: &Trial) -> io::Result<()> {
    let mut c = Command::new(selfupdate::program_in(&t.backup, &exe_name()))
        .arg(selfupdate::WATCH_ARG)
        .arg(d)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pipe = c.stdin.take().ok_or_else(|| io::Error::other("no pipe"))?;
    if let Ok(mut w) = WATCHER.lock() {
        *w = Some((c, pipe));
    }
    Ok(())
}

/// The install failed: nothing to watch.
pub(crate) fn stop_watcher() {
    if let Some((mut c, _)) = WATCHER.lock().ok().and_then(|mut w| w.take()) {
        let _ = c.kill();
    }
}

/// A console program of Windows, without its window: the watcher and the guard have no console, and each start would flash a black one.
fn console(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(NO_WINDOW);
    }
    c
}

/// The real processes of the watcher.
struct Procs {
    exe: String,
    /// the guard stops the new version it watches by its pid (nobody holds its handle)
    pid: Option<u32>,
}

impl Runner for Procs {
    fn restore(&mut self, t: &Trial) -> io::Result<()> {
        match selfupdate::restore(t) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                admin::restore(&t.backup, &t.unit)
            }
            r => r,
        }
    }
    fn launch(&mut self, unit: &Path, ours: bool) -> io::Result<Option<Child>> {
        if cfg!(windows) && !ours {
            return Ok(None);
        }
        let mut c = Command::new(selfupdate::program_in(unit, &self.exe));
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c.spawn().map(Some)
    }
    fn stop(&mut self, child: Option<&mut Child>) {
        match child {
            Some(c) => {
                let _ = c.kill();
                let _ = c.wait();
            }
            // Windows: the installer started the new version; it carries the installed name, the watcher does not
            None if self.pid.is_some() => kill_pid(self.pid.unwrap_or(0)),
            None if cfg!(windows) => {
                let _ = console("taskkill")
                    .args([
                        "/F",
                        "/IM",
                        &format!(
                            "{}.exe",
                            self.exe.trim_end_matches(".exe").trim_end_matches("-prev")
                        ),
                    ])
                    .status();
            }
            None => {}
        }
    }
}

/// `mzlab --selfupdate-watch <dir>`: the copy of the old version watches the new one; exit 0 kept, 3 returned, 1 error.
pub fn watch_mode() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next()?;
    if first == selfupdate::GUARD_ARG {
        return Some(guard_mode(args));
    }
    if first != selfupdate::WATCH_ARG {
        return None;
    }
    let d = PathBuf::from(args.next()?);
    let mut run = Procs {
        exe: exe_name(),
        pid: None,
    };
    Some(
        match selfupdate::watch(
            &d,
            &mut io::stdin(),
            &mut run,
            selfupdate::LIMIT,
            Duration::from_millis(500),
        ) {
            Ok(selfupdate::Verdict::Keep) => 0,
            Ok(_) => 3,
            Err(e) => {
                selfupdate::log(&d, &format!("watch failed: {e}"));
                1
            }
        },
    )
}

/// `mzlab --selfupdate-guard <dir> <pid>`: the old copy watches the new version the user started (an install made at close); exit codes as the watcher's.
fn guard_mode(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let (Some(d), Some(pid)) = (
        args.next().map(PathBuf::from),
        args.next().and_then(|p| p.to_str()?.parse::<u32>().ok()),
    ) else {
        return 1;
    };
    let mut run = Procs {
        exe: exe_name(),
        pid: Some(pid),
    };
    match selfupdate::guard(
        &d,
        &mut || pid_alive(pid),
        &mut run,
        selfupdate::LIMIT,
        Duration::from_millis(500),
    ) {
        Ok(selfupdate::Verdict::Keep) => 0,
        Ok(_) => 3,
        Err(e) => {
            selfupdate::log(&d, &format!("guard failed: {e}"));
            1
        }
    }
}

fn pid_alive(pid: u32) -> bool {
    let out = if cfg!(windows) {
        console("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
    } else {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
    };
    out.unwrap_or(false)
}

fn kill_pid(pid: u32) {
    let _ = if cfg!(windows) {
        console("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .status()
    } else {
        Command::new("kill").args(["-9", &pid.to_string()]).status()
    };
}

/// After an install made at close the new version, started by the user, asks the old copy to guard it (once per start). `start` calls it first
/// thing in `setup`, so a start that fails while the window is built is guarded too; `probe` calls it again, which is then a no-op.
pub(crate) fn arm_guard(d: &Path) {
    let Some(t) = selfupdate::guard_wanted(d) else {
        return;
    };
    let spawned = Command::new(selfupdate::program_in(&t.backup, &exe_name()))
        .arg(selfupdate::GUARD_ARG)
        .arg(d)
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if spawned.is_err() {
        selfupdate::disarm_guard(d); // the mark means "a guard runs": without one, `probe` tries again
    }
    selfupdate::log(
        d,
        &match spawned {
            Ok(_) => format!("guard started for {}", t.to),
            Err(e) => format!("guard did not start: {e}"),
        },
    );
}
