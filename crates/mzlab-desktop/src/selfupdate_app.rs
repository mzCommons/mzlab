//! Self-update of the binary (feature `app`): the Tauri updater reads `latest.json` of the latest release and checks the downloaded artifact
//! with the project's public key (compiled in from `tauri.conf.json`, never signed by Apple or Microsoft). Before installing, the current
//! version is copied and that copy watches the new one start (`mzlab_desktop::selfupdate`). Without a public key, or for a `.deb` install,
//! the commands answer `off` and the page keeps the «new version» notice with its download link. In a Microsoft Store install they
//! answer `none`: the Store brings new versions (`mzlab_desktop::msstore`).

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzlab_desktop::selfupdate::{self, Runner, Trial};
use mzlab_desktop::selfupdate_pending as pending;
use mzlab_desktop::State;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_updater::UpdaterExt;

/// Whether the updater plugin was registered (a public key is compiled in).
pub struct Enabled(pub bool);

/// Only a local test server may replace the endpoint (plain http on 127.0.0.1); the signature is still checked with the compiled key.
pub(crate) const TEST_ENDPOINT: &str = "MZLAB_SELFUPDATE_TEST_ENDPOINT";

/// Registers the updater plugin when a public key is compiled in (and records whether it did).
pub fn register(
    b: tauri::Builder<tauri::Wry>,
    ctx: &mut tauri::Context,
) -> tauri::Builder<tauri::Wry> {
    // a Store install is updated by the Store only: no updater plugin at all
    let on = prepare(ctx) && !mzlab_desktop::msstore::store_install();
    let b = b.manage(Enabled(on));
    if on {
        b.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        b
    }
}

/// `true` when the configuration carries a public key. Applies the local test endpoint, if set.
fn prepare(ctx: &mut tauri::Context) -> bool {
    let Some(up) = ctx.config_mut().plugins.0.get_mut("updater") else {
        return false;
    };
    let key = up.get("pubkey").and_then(|k| k.as_str());
    // the same key signs the manifest of the web part (SEC-WEB-MANIFEST-SIGN)
    mzlab_desktop::update::sign::set_pubkey(key);
    let has_key = key.is_some_and(|k| !k.trim().is_empty());
    if let Ok(url) = std::env::var(TEST_ENDPOINT)
        && has_key
        && url.starts_with("http://127.0.0.1:")
    {
        up["endpoints"] = serde_json::json!([url]);
        up["dangerousInsecureTransportProtocol"] = serde_json::Value::Bool(true);
    }
    has_key
}

/// The bundles that install a new version in place: the `.app` (macOS), the AppImage and the NSIS installer (Windows).
fn unit() -> Option<PathBuf> {
    let kind = match tauri::utils::platform::bundle_type() {
        Some(BundleType::AppImage) => "appimage",
        Some(BundleType::Nsis) => "nsis",
        _ => "",
    };
    let ok = selfupdate::bundle_installs(cfg!(target_os = "macos"), kind);
    let exe = std::env::current_exe().ok()?;
    let img = std::env::var_os("APPIMAGE").map(PathBuf::from);
    ok.then(|| selfupdate::install_unit(&exe, img.as_deref()))
        .flatten()
}

pub(crate) fn dir(app: &AppHandle) -> Option<PathBuf> {
    mzlab_desktop::portable::settings_dir(app.path().app_data_dir().ok())
        .map(|d| d.join(selfupdate::DIR))
}

fn enabled(app: &AppHandle) -> bool {
    app.try_state::<Enabled>().is_some_and(|e| e.0)
        && unit().is_some()
        && mzlab_desktop::portable::active().is_none()
}

fn off() -> String {
    r#"{"status":"off"}"#.to_string()
}

/// Is a newer version installable? `{status: "newer", version}`, `none`, `skipped` (silent check of a version that already failed to
/// start here), `off` (the page shows the notice instead) or `error` with `detail`; `rolled` once after a return to the previous version.
#[tauri::command]
pub async fn selfupdate_check(app: AppHandle, silent: bool) -> String {
    if mzlab_desktop::msstore::store_install() {
        return r#"{"status":"none"}"#.to_string();
    }
    if !enabled(&app) {
        return off();
    }
    let d = dir(&app);
    let rolled = d.as_deref().and_then(selfupdate::rolled);
    let mut out = match app.updater().map_err(|e| e.to_string()) {
        Ok(u) => match u.check().await {
            Ok(Some(u)) if silent && rolled.as_ref().is_some_and(|r| r.version == u.version) => {
                serde_json::json!({"status": "skipped", "version": u.version})
            }
            Ok(Some(u)) => serde_json::json!({"status": "newer", "version": u.version}),
            Ok(None) => serde_json::json!({"status": "none"}),
            Err(e) => serde_json::json!({"status": "error", "detail": e.to_string()}),
        },
        Err(e) => serde_json::json!({"status": "error", "detail": e}),
    };
    if let (Some(r), Some(d)) = (rolled.filter(|r| !r.told), d.as_deref()) {
        out["rolled"] = serde_json::json!({"version": r.version, "back_to": r.back_to});
        selfupdate::mark_told(d);
    }
    out.to_string()
}

/// Downloads and checks an update (the updater checks the signature), reporting `selfupdate-progress {bytes,total}`.
async fn fetch(
    app: &AppHandle,
    u: &tauri_plugin_updater::Update,
) -> tauri_plugin_updater::Result<Vec<u8>> {
    let (h, mut got) = (app.clone(), 0u64);
    u.download(
        |n, total| {
            got += n as u64;
            let _ = h.emit(
                "selfupdate-progress",
                serde_json::json!({"bytes": got, "total": total}),
            );
        },
        || {},
    )
    .await
}

/// One background download at a time.
static PREFETCHING: AtomicBool = AtomicBool::new(false);

/// Downloads the newer version in the background and keeps it checked in `selfupdate/pending/`, so that «Install and relaunch» only
/// installs. Progress as `selfupdate-progress`, then `selfupdate-ready {version}`; every download is logged. An interrupted download
/// starts again at the next check. JSON `{status: "ready", version}`, `busy`, `none`, `off` or `error` with `detail`.
#[tauri::command]
pub async fn selfupdate_prefetch(app: AppHandle) -> String {
    let (Some(d), true) = (dir(&app), enabled(&app)) else {
        return off();
    };
    if PREFETCHING.swap(true, Ordering::SeqCst) {
        return r#"{"status":"busy"}"#.to_string();
    }
    let out = prefetch(&app, &d).await;
    PREFETCHING.store(false, Ordering::SeqCst);
    match out {
        Ok(Some(v)) => {
            let _ = app.emit("selfupdate-ready", serde_json::json!({"version": v}));
            serde_json::json!({"status": "ready", "version": v})
        }
        Ok(None) => serde_json::json!({"status": "none"}),
        Err(e) => {
            selfupdate::log(&d, &format!("background download failed: {e}"));
            serde_json::json!({"status": "error", "detail": e})
        }
    }
    .to_string()
}

async fn prefetch(app: &AppHandle, d: &Path) -> Result<Option<String>, String> {
    let u = match app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
    {
        Some(u) if selfupdate::rolled(d).is_none_or(|r| r.version != u.version) => u,
        _ => return Ok(None),
    };
    pending::prune(d, &u.version);
    if pending::ready(d, &u.version, |b| u.verify(b).is_ok()) {
        return Ok(Some(u.version));
    }
    let bytes = fetch(app, &u).await.map_err(|e| e.to_string())?;
    pending::store(d, &u.version, &bytes).map_err(|e| e.to_string())?;
    selfupdate::log(
        d,
        &format!(
            "background download {}: {} bytes, checked and kept",
            u.version,
            bytes.len()
        ),
    );
    Ok(Some(u.version))
}

/// The pipe to the watcher: it stays open while this process lives, so the watcher sees the old version end.
static WATCHER: Mutex<Option<(Child, ChildStdin)>> = Mutex::new(None);

/// Downloads and checks the new version (progress as `selfupdate-progress` `{bytes, total}`), keeps a copy of this one, starts the watcher,
/// installs and closes: the watcher starts the new version (on Windows the installer does). JSON `{status: "restarting"}` or `error`.
#[tauri::command]
pub async fn selfupdate_install(app: AppHandle) -> String {
    match install(&app, false).await {
        Ok(()) => {
            let h = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                h.exit(0);
            });
            r#"{"status":"restarting"}"#.to_string()
        }
        Err(e) => serde_json::json!({"status": "error", "detail": e}).to_string(),
    }
}

/// `quit`: the install of a closing app (`selfupdate_quit.rs`): only a download already kept is used, no watcher starts (the user starts the new
/// version, and its guard takes over).
pub(crate) async fn install(app: &AppHandle, quit: bool) -> Result<(), String> {
    let (Some(unit), Some(d)) = (unit().filter(|_| enabled(app)), dir(app)) else {
        return Err("this installation cannot update itself".into());
    };
    let state = app.state::<Arc<State>>().inner().clone();
    let mut updater = app.updater_builder();
    if quit {
        updater = updater.timeout(Duration::from_secs(10)); // the window is still there: a slow network must not hold it
    }
    let updater = updater
        .on_before_exit(move || state.cleanup())
        .build()
        .map_err(|e| e.to_string())?;
    let Some(u) = updater.check().await.map_err(|e| e.to_string())? else {
        pending::prune(&d, ""); // a kept download that is no longer newer: gone, or every close would ask the network about it
        return Err("no newer version".into());
    };
    // the user closed the app: the Windows installer must not open it again (by default it starts the new version)
    let u = u.restart_after_install(!quit);
    let bytes = match pending::take(&d, &u.version, |b| u.verify(b).is_ok()) {
        Some(b) => {
            selfupdate::log(
                &d,
                &format!("install {} from the background download", u.version),
            );
            b
        }
        None if quit => return Err("no downloaded update is waiting".into()),
        None => fetch(app, &u).await.map_err(|e| e.to_string())?,
    };
    let backup = selfupdate::backup(&d, &unit).map_err(|e| format!("copy of this version: {e}"))?;
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(&backup)
        .status();
    let t = Trial {
        from: u.current_version.clone(),
        to: u.version.clone(),
        unit,
        backup,
        quit,
    };
    selfupdate::begin(&d, &t).map_err(|e| e.to_string())?;
    selfupdate::log(&d, &format!("install {} over {}", t.to, t.from));
    if let Err(e) = (!quit).then(|| start_watcher(&d, &t)).transpose() {
        selfupdate::abandon(&d);
        return Err(format!("watcher: {e}"));
    }
    // in memory now, and on Windows this process ends inside `install`
    pending::discard(&d, &u.version);
    // macOS: swap only `Contents/` inside the installed `.app`, so the Dock keeps its icon for the folder; on a failure the plugin installs, unless the archive itself was refused
    #[cfg(target_os = "macos")]
    let in_place = selfupdate::swap::try_install(&d, &t.unit, &bytes);
    #[cfg(not(target_os = "macos"))]
    let in_place = Ok::<bool, String>(false);
    // Windows: the installer runs and this process exits inside `install`
    let done = in_place.and_then(|yes| {
        if yes {
            Ok(())
        } else {
            u.install(bytes).map_err(|e| e.to_string())
        }
    });
    if let Err(e) = done {
        if let Some((mut c, _)) = WATCHER.lock().ok().and_then(|mut w| w.take()) {
            let _ = c.kill();
        }
        selfupdate::abandon(&d);
        selfupdate::log(&d, &format!("install failed, nothing changed: {e}"));
        return Err(e);
    }
    Ok(())
}

fn exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "mzlab".into())
}

fn start_watcher(d: &Path, t: &Trial) -> io::Result<()> {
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

/// The real processes of the watcher.
struct Procs {
    exe: String,
    /// the guard stops the new version it watches by its pid (nobody holds its handle)
    pid: Option<u32>,
}

impl Runner for Procs {
    fn launch(&mut self, unit: &Path, restored: bool) -> io::Result<Option<Child>> {
        if cfg!(windows) && !restored {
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
                let _ = Command::new("taskkill")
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
        Command::new("tasklist")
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
        Command::new("taskkill")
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

/// Confirmed by the page itself: its engine is up.
#[tauri::command]
pub fn selfupdate_ok(app: AppHandle) {
    super::selfupdate_try::ready();
    if let Some(d) = dir(&app)
        && selfupdate::confirm(&d)
    {
        selfupdate::log(&d, "engine started in the new version");
    }
}

/// First thing of `setup`: the guard of an install made at close starts before the folders, the web part and the window.
pub(crate) fn arm_first(app: &AppHandle) {
    if let Some(d) = dir(app) {
        arm_guard(&d);
    }
}

/// Asks the page whether its engine has started; it answers with `selfupdate_ok`.
pub(crate) const ASK_READY: &str =
    "window.MZLAB_LR && window.__TAURI__ && window.__TAURI__.core.invoke('selfupdate_ok')";

/// While a trial is open the window is asked once a second whether the page's engine has started (works with any web part).
pub fn probe(app: &AppHandle, win: &WebviewWindow) {
    let Some(d) = dir(app) else { return };
    if selfupdate::trial(&d).is_none() {
        selfupdate::sweep(&d);
        return;
    }
    arm_guard(&d);
    let win = win.clone();
    std::thread::spawn(move || {
        for _ in 0..selfupdate::LIMIT.as_secs() {
            std::thread::sleep(Duration::from_secs(1));
            if selfupdate::confirmed(&d) || selfupdate::trial(&d).is_none() {
                return;
            }
            let _ = win.eval(ASK_READY);
        }
    });
}
