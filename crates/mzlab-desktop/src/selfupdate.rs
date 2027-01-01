//! Safety net of the app's self-update (the Tauri updater installs a new binary signed with the project's own key). Before the install the
//! current install unit (the `.app` bundle, the AppImage file or the Windows `.exe`) is copied into the app data folder; that copy of the OLD
//! binary then runs as a watcher (`--selfupdate-watch`): it starts the new version and puts the old one back when the new page's engine does not
//! boot in time. Pure file logic here (tested without a window); the Tauri glue is `selfupdate_app.rs` of the binary.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Folder of the safety net inside the app data folder.
pub const DIR: &str = "selfupdate";
/// Argument of the guard: the old copy that watches a new version the USER started (an install made when the app closed): `<dir> <pid>`.
pub const GUARD_ARG: &str = "--selfupdate-guard";
/// Argument that turns the binary into the watcher (handled in `main` before any window exists).
pub const WATCH_ARG: &str = "--selfupdate-watch";
/// How long the new version has to boot its engine, from its launch (old PCs included: a normal start takes a few seconds).
pub const LIMIT: Duration = Duration::from_secs(180);

const TRIAL: &str = "trial.json";
const OK: &str = "ok";
const ROLLED: &str = "rolled.json";
const PREV: &str = "prev";
const LOG: &str = "watch.log";
const GUARD: &str = "guard";
const TRIED: &str = "tried";

/// One install under watch: versions, where the app is installed and where its copy is.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Trial {
    pub from: String,
    pub to: String,
    pub unit: PathBuf,
    pub backup: PathBuf,
    /// installed when the app closed (not by «Install and relaunch»): nobody started the new version, the guard watches the next start
    #[serde(default)]
    pub quit: bool,
    /// the new program, still beside the old one (`selfupdate_place::stage`): the watcher puts it in place once the old one has ended
    #[serde(default)]
    pub staged: Option<PathBuf>,
}

/// A new version that did not start and was replaced by the previous one; `told` once the page has said so.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Rolled {
    pub version: String,
    pub back_to: String,
    #[serde(default)]
    pub told: bool,
}

/// The program to run inside a unit or its copy: the binary inside a bundle, else the unit itself.
pub fn program_in(unit: &Path, exe_name: &str) -> PathBuf {
    if unit.extension().is_some_and(|e| e == "app") {
        unit.join("Contents").join("MacOS").join(exe_name)
    } else {
        unit.to_path_buf()
    }
}

/// Copies the unit (file or folder, symbolic links kept as links) to `<dir>/prev/<name>`, replacing an older copy.
/// On Windows the copy gets another name (`<stem>-prev.exe`): the installer stops every running `mzlab.exe` by name.
/// A copy that fails (a full disk) is taken away.
pub fn backup(dir: &Path, unit: &Path) -> io::Result<PathBuf> {
    let prev = dir.join(PREV);
    if prev.exists() {
        fs::remove_dir_all(&prev)?;
    }
    fs::create_dir_all(&prev)?;
    let name = unit
        .file_name()
        .ok_or_else(|| io::Error::other("install unit without a name"))?;
    let mut dest = prev.join(name);
    if cfg!(target_os = "windows")
        && unit
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        let stem = unit.file_stem().unwrap_or(name).to_string_lossy();
        dest = prev.join(format!("{stem}-prev.exe"));
    }
    copy_all(unit, &dest).inspect_err(|_| {
        let _ = fs::remove_dir_all(&prev);
    })?;
    Ok(dest)
}

pub(crate) fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(fs::read_link(from)?, to);
        #[cfg(not(unix))]
        return fs::copy(from, to).map(|_| ());
    }
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    // `fs::copy` keeps the permission bits (the executable bit of the AppImage and of the bundle's binary)
    fs::copy(from, to).map(|_| ())
}

/// Starts a watch: writes the trial and clears the marks of an earlier one. When it cannot be written, the copy of this version and the staged
/// program are taken away: nothing is installed, and they may be what fills the disk.
pub fn begin(dir: &Path, t: &Trial) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let _ = fs::remove_file(dir.join(OK));
    let _ = fs::remove_file(dir.join(ROLLED));
    write_atomic(
        &dir.join(TRIAL),
        &serde_json::to_vec(t).map_err(io::Error::other)?,
    )
    .inspect_err(|_| {
        if let Some(p) = &t.staged {
            let _ = fs::remove_file(p);
        }
        abandon(dir);
    })
}

/// The trial being watched, if any.
pub fn trial(dir: &Path) -> Option<Trial> {
    serde_json::from_slice(&fs::read(dir.join(TRIAL)).ok()?).ok()
}

/// Called by the new version once its engine is up: marks the trial as passed. `true` when a trial was open.
pub fn confirm(dir: &Path) -> bool {
    if trial(dir).is_none() || dir.join(OK).exists() {
        return false;
    }
    write_atomic(&dir.join(OK), b"ok").is_ok()
}

pub fn confirmed(dir: &Path) -> bool {
    dir.join(OK).exists()
}

/// Remembers that `version` was tried here, whoever asked for it: the app never tries the same version again by itself, or an install that fails
/// each time would start the app over and over.
pub fn note_tried(dir: &Path, version: &str) {
    let _ =
        fs::create_dir_all(dir).and_then(|()| write_atomic(&dir.join(TRIED), version.as_bytes()));
}

pub fn tried(dir: &Path, version: &str) -> bool {
    fs::read_to_string(dir.join(TRIED)).is_ok_and(|v| v == version)
}

/// Gives up a trial that never started (the install failed): the copy and the marks go.
pub fn abandon(dir: &Path) {
    if let Some(p) = trial(dir).and_then(|t| t.staged) {
        let _ = fs::remove_file(p);
    }
    let _ = fs::remove_file(dir.join(TRIAL));
    let _ = fs::remove_file(dir.join(OK));
    let _ = fs::remove_dir_all(dir.join(PREV));
}

/// Removes a copy that no trial needs any more, and a download that did not end. On Windows the watcher runs from the copy, so it cannot delete it when it ends, and after a return
/// to the previous version it stays on every system: the next start of the app does it, or the copy would keep the size of the app until the next update.
pub fn sweep(dir: &Path) {
    crate::selfupdate_pending::drop_partial(dir);
    if trial(dir).is_none() {
        let _ = fs::remove_dir_all(dir.join(PREV));
    }
}

/// Puts the copy back in place of the unit: the unit is first moved aside (`<name>.bad`, removed at the end), so a failed copy can be undone.
pub fn restore(t: &Trial) -> io::Result<()> {
    // a `.app`: exchange only `Contents/`, so the folder the Dock follows stays (any failure leaves the unit as it was, then the general way runs)
    if swap::is_bundle(&t.unit)
        && swap::is_bundle(&t.backup)
        && swap::restore(&t.unit, &t.backup).is_ok()
    {
        return Ok(());
    }
    let mut bad = t.unit.clone().into_os_string();
    bad.push(".bad");
    let bad = PathBuf::from(bad);
    remove_any(&bad);
    if t.unit.exists() {
        fs::rename(&t.unit, &bad)?;
    }
    if let Err(e) = copy_all(&t.backup, &t.unit) {
        remove_any(&t.unit);
        let _ = fs::rename(&bad, &t.unit);
        return Err(e);
    }
    remove_any(&bad);
    Ok(())
}

fn remove_any(p: &Path) {
    let _ = if p.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    };
}

/// The note of a return to the previous version, if any.
pub fn rolled(dir: &Path) -> Option<Rolled> {
    serde_json::from_slice(&fs::read(dir.join(ROLLED)).ok()?).ok()
}

/// Records that the page told the user about the return (the note stays: the silent check skips that version).
pub fn mark_told(dir: &Path) {
    if let Some(mut r) = rolled(dir) {
        r.told = true;
        if let Ok(b) = serde_json::to_vec(&r) {
            let _ = write_atomic(&dir.join(ROLLED), &b);
        }
    }
}

fn write_atomic(p: &Path, body: &[u8]) -> io::Result<()> {
    let tmp = p.with_extension("part");
    fs::write(&tmp, body)
        .and_then(|()| fs::rename(&tmp, p))
        .inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
}

/// One decision of the watcher.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Wait,
    Keep,
    Rollback,
}

/// Confirmed = keep; the new version gone without confirming, or out of time = back to the previous one.
pub fn verdict(confirmed: bool, exited: bool, elapsed: Duration, limit: Duration) -> Verdict {
    if confirmed {
        Verdict::Keep
    } else if exited || elapsed >= limit {
        Verdict::Rollback
    } else {
        Verdict::Wait
    }
}

/// How the watcher starts and stops programs (real processes in the app, fakes in the tests).
pub trait Runner {
    /// Starts the program of the unit; `None` when the system starts it (the Windows installer restarts the new version itself), never with `ours`
    /// (the previous version put back, or a program that no installer wrote).
    fn launch(&mut self, unit: &Path, ours: bool) -> io::Result<Option<Child>>;
    /// Puts the copy back; the app asks for the password where this user cannot write the program.
    fn restore(&mut self, t: &Trial) -> io::Result<()> {
        restore(t)
    }
    /// Stops a new version that hangs without confirming (by its handle, or by name when the system started it).
    fn stop(&mut self, child: Option<&mut Child>);
}

/// The watch: waits for the old process to end (its pipe on our stdin closes), starts the new version and waits for its confirmation;
/// otherwise stops it, puts the copy back, starts the previous version and writes `rolled.json`. Every step goes to `watch.log`.
pub fn watch(
    dir: &Path,
    wait_parent: &mut dyn Read,
    run: &mut dyn Runner,
    limit: Duration,
    tick: Duration,
) -> io::Result<Verdict> {
    let mut sink = Vec::new();
    let _ = wait_parent.read_to_end(&mut sink);
    let t = trial(dir).ok_or_else(|| io::Error::other("no trial to watch"))?;
    log(dir, &format!("watch {} -> {}", t.from, t.to));
    if let Some(new) = &t.staged
        && let Err(e) = settle(new, &t.unit, limit.min(SETTLE), tick)
    {
        log(dir, &format!("{} was not put in place: {e}", t.to));
        note_rolled(dir, &t)?;
        abandon(dir);
        run.launch(&t.unit, true)?;
        return Ok(Verdict::Rollback);
    }
    let mut child = run.launch(&t.unit, t.staged.is_some())?;
    let start = Instant::now();
    loop {
        let exited = match child.as_mut() {
            Some(c) => c.try_wait()?.is_some(),
            None => false,
        };
        match verdict(confirmed(dir), exited, start.elapsed(), limit) {
            Verdict::Wait => std::thread::sleep(tick),
            Verdict::Keep => return keep(dir, &t, start.elapsed()),
            Verdict::Rollback => {
                let relaunch = roll_back(dir, &t, run, child.as_mut(), exited, start.elapsed())?;
                if let Some(mut c) = relaunch {
                    // the restored version runs on its own: the watcher does not wait for it
                    let _ = c.try_wait();
                }
                return Ok(Verdict::Rollback);
            }
        }
    }
}

/// How long a program that has just ended can still be held by the system (Windows, a virus scanner).
const SETTLE: Duration = Duration::from_secs(30);

/// Renames the staged program over the old one, tried again while the system still holds it.
fn settle(new: &Path, unit: &Path, limit: Duration, tick: Duration) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match fs::rename(new, unit) {
            Ok(()) => return Ok(()),
            Err(e) if start.elapsed() >= limit || e.kind() == io::ErrorKind::NotFound => {
                return Err(e)
            }
            Err(_) => std::thread::sleep(tick),
        }
    }
}

fn keep(dir: &Path, t: &Trial, took: Duration) -> io::Result<Verdict> {
    log(
        dir,
        &format!("{} started in {:.1} s: kept", t.to, took.as_secs_f64()),
    );
    let _ = fs::remove_file(dir.join(TRIAL));
    let _ = fs::remove_file(dir.join(GUARD));
    let _ = fs::remove_dir_all(dir.join(PREV));
    Ok(Verdict::Keep)
}

/// Stops the new version, puts the copy back, writes `rolled.json`, starts the previous version (returned so the caller may leave it running).
fn roll_back(
    dir: &Path,
    t: &Trial,
    run: &mut dyn Runner,
    child: Option<&mut Child>,
    exited: bool,
    took: Duration,
) -> io::Result<Option<Child>> {
    let why = if exited {
        "closed before its engine started"
    } else {
        "its engine did not start in time"
    };
    log(
        dir,
        &format!(
            "{} {why} ({:.1} s): back to {}",
            t.to,
            took.as_secs_f64(),
            t.from
        ),
    );
    run.stop(child);
    run.restore(t)?;
    note_rolled(dir, t)?;
    let _ = fs::remove_file(dir.join(TRIAL));
    let _ = fs::remove_file(dir.join(GUARD));
    let c = run.launch(&t.unit, true)?;
    log(dir, &format!("{} restored and started", t.from));
    Ok(c)
}

fn note_rolled(dir: &Path, t: &Trial) -> io::Result<()> {
    let r = Rolled {
        version: t.to.clone(),
        back_to: t.from.clone(),
        told: false,
    };
    write_atomic(
        &dir.join(ROLLED),
        &serde_json::to_vec(&r).map_err(io::Error::other)?,
    )
}

/// Marks that a guard watches the open trial; `false` when one already does (the new version asks once per start).
pub fn arm_guard(dir: &Path) -> bool {
    if trial(dir).is_none() || dir.join(GUARD).exists() {
        return false;
    }
    write_atomic(&dir.join(GUARD), b"1").is_ok()
}

/// Takes the guard mark back when the guard did not start, so the next request (`probe`) can arm it again.
pub fn disarm_guard(dir: &Path) {
    let _ = fs::remove_file(dir.join(GUARD));
}

/// The trial of an install made at close that this start must guard, once per start (`None` for a normal install, a closed trial or a guard already armed).
/// Called as the first thing of the start and again once the window exists: the second call finds the mark and does nothing.
pub fn guard_wanted(dir: &Path) -> Option<Trial> {
    trial(dir).filter(|t| t.quit).filter(|_| arm_guard(dir))
}

/// The guard of an install made when the app closed: the new version was started by the user, so it is not launched here; `alive` says
/// whether that process still runs. Confirmed = keep; gone or out of time without confirming = stop it, put the copy back, start the previous version.
pub fn guard(
    dir: &Path,
    alive: &mut dyn FnMut() -> bool,
    run: &mut dyn Runner,
    limit: Duration,
    tick: Duration,
) -> io::Result<Verdict> {
    let t = trial(dir).ok_or_else(|| io::Error::other("no trial to guard"))?;
    log(dir, &format!("guard {} -> {}", t.from, t.to));
    let start = Instant::now();
    loop {
        let exited = !alive();
        match verdict(confirmed(dir), exited, start.elapsed(), limit) {
            Verdict::Wait => std::thread::sleep(tick),
            Verdict::Keep => return keep(dir, &t, start.elapsed()),
            Verdict::Rollback => {
                roll_back(dir, &t, run, None, exited, start.elapsed())?;
                return Ok(Verdict::Rollback);
            }
        }
    }
}

/// Keep the recent decisions of the watcher. A log failure must never prevent a rollback.
pub fn log(dir: &Path, line: &str) {
    let _ = write_log(&dir.join(LOG), line);
}

// Installation errors can contain arbitrary paths, including spaces and newlines.
// Keep the operation, not the error detail. Old records with paths are discarded below.
fn log_message(line: &str) -> &str {
    let private = |s: &str| s.len() > 512 || s.contains(['/', '\\', '\r', '\n']);
    if !private(line) {
        return line;
    }
    match line.split_once(':') {
        Some((operation, _)) if !private(operation) => operation,
        _ => "details omitted",
    }
}

fn write_log(path: &Path, line: &str) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};

    const LIMIT: usize = 64 * 1024;
    if path.is_symlink() {
        return Ok(());
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    // The app and the watcher can both be writing. Do not wait for another process.
    if file.try_lock().is_err() {
        return Ok(());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let entry = format!("{now} {}\n", log_message(line));
    let len = file.metadata()?.len();
    // When full, retain the newest half so the next append needs no rewrite.
    let start = if len > (LIMIT - entry.len()) as u64 {
        len - (LIMIT / 2) as u64
    } else {
        0
    };
    file.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    (&mut file).take(LIMIT as u64).read_to_end(&mut tail)?;
    // Drop a partial first line and any old entries with paths.
    if start > 0
        || tail.contains(&b'/')
        || tail.contains(&b'\\')
        || (!tail.is_empty() && !tail.ends_with(b"\n"))
    {
        file.rewind()?;
        for record in tail
            .split_inclusive(|&b| b == b'\n')
            .skip(usize::from(start > 0))
        {
            if !record.contains(&b'/') && !record.contains(&b'\\') && record.ends_with(b"\n") {
                file.write_all(record)?;
            }
        }
        let retained = file.stream_position()?;
        file.set_len(retained)?;
    }
    file.write_all(entry.as_bytes())?;
    file.unlock()
}

#[path = "selfupdate_swap.rs"]
pub mod swap;

#[cfg(test)]
#[path = "selfupdate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "selfupdate_log_tests.rs"]
mod log_tests;
