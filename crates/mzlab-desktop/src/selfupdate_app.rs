//! Self-update of the binary (feature `app`): the Tauri updater reads `latest.json` of the latest release and checks the downloaded artifact
//! with the project's public key (compiled in from `tauri.conf.json`, never signed by Apple or Microsoft). Before installing, the current
//! version is copied and that copy watches the new one start (`mzlab_desktop::selfupdate`). Where the new version goes: `selfupdate_place`. Without a public
//! key, or for a program of no release, the commands answer `off` with `why`. In a Microsoft Store install they answer `none`: the Store brings new
//! versions (`mzlab_desktop::msstore`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mzlab_desktop::selfupdate::{self, Trial};
use mzlab_desktop::selfupdate_admin as admin;
use mzlab_desktop::selfupdate_channel as channel;
use mzlab_desktop::selfupdate_pending as pending;
use mzlab_desktop::selfupdate_place::{self as place, Place, Way};
use mzlab_desktop::State;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_updater::{Error, Update, UpdaterBuilder, UpdaterExt};

use super::selfupdate_here::{here, running, unquarantine};
use super::selfupdate_procs::{arm_guard, start_watcher, stop_watcher};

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

pub(crate) fn dir(app: &AppHandle) -> Option<PathBuf> {
    mzlab_desktop::portable::settings_dir(app.path().app_data_dir().ok())
        .map(|d| d.join(selfupdate::DIR))
}

/// Where the new version goes, or why this copy cannot install one: `key` (a build without the public key), `build`, `readonly`.
fn ready(app: &AppHandle) -> Result<Place, &'static str> {
    if !app.try_state::<Enabled>().is_some_and(|e| e.0) {
        return Err("key");
    }
    here().map_err(|no| no.key())
}

fn off(why: &str) -> String {
    serde_json::json!({"status": "off", "why": why}).to_string()
}

/// The updater, asking for the package of this installation.
fn updater_for(app: &AppHandle, at: &Place) -> UpdaterBuilder {
    // the check only: the download of the package has no limit
    let b = app.updater_builder().timeout(Duration::from_secs(20));
    match at
        .target(std::env::consts::ARCH)
        .or_else(crate::selfupdate_here::native)
    {
        Some(t) => b.target(t),
        None => b,
    }
}

/// The newer version to offer: of the releases and, with «Test builds» on, of the builds of main.
async fn newest(
    d: Option<&Path>,
    make: impl Fn() -> UpdaterBuilder,
) -> Result<Option<Update>, Error> {
    let release = make().build()?.check().await;
    if !d.is_some_and(channel::on) {
        return release;
    }
    let test = std::env::var(TEST_ENDPOINT).ok();
    let build = async {
        let list = channel::source(test.as_deref()).parse()?;
        make().endpoints(vec![list])?.build()?.check().await
    };
    channel::choose(release, build.await, |u| u.version.clone())
}

/// Is a newer version installable? `{status: "newer", version, hint}` (`hint`: `Place::hint`), `none`, `skipped` (silent check of a version that already failed to
/// start here), `off` with `why` (the page says it in one line) or `error` with `detail`; `rolled` once after a return to the previous version.
/// `builds`: the switch «Test builds»; where the app can install them the answer repeats it.
#[tauri::command]
pub async fn selfupdate_check(app: AppHandle, silent: bool, builds: Option<bool>) -> String {
    if mzlab_desktop::msstore::store_install() {
        return r#"{"status":"none"}"#.to_string();
    }
    let at = match ready(&app) {
        Ok(at) => at,
        Err(why) => return off(why),
    };
    let d = dir(&app);
    if let (Some(d), Some(on)) = (d.as_deref(), builds)
        && let Err(e) = channel::set(d, on)
    {
        selfupdate::log(d, &format!("the switch of the test builds: {e}"));
    }
    let rolled = d.as_deref().and_then(selfupdate::rolled);
    let mut out = match newest(d.as_deref(), || updater_for(&app, &at)).await {
        Ok(Some(u)) if silent && rolled.as_ref().is_some_and(|r| r.version == u.version) => {
            serde_json::json!({"status": "skipped", "version": u.version})
        }
        Ok(Some(u)) => {
            serde_json::json!({"status": "newer", "version": u.version, "hint": at.hint()})
        }
        Ok(None) => serde_json::json!({"status": "none"}),
        // that release has no package for this installation
        Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => {
            serde_json::json!({"status": "off", "why": "package"})
        }
        Err(e) => serde_json::json!({"status": "error", "detail": e.to_string()}),
    };
    out["builds"] = d.as_deref().is_some_and(channel::on).into();
    if let (Some(r), Some(d)) = (rolled.filter(|r| !r.told), d.as_deref()) {
        out["rolled"] = serde_json::json!({"version": r.version, "back_to": r.back_to});
        selfupdate::mark_told(d);
    }
    out.to_string()
}

/// Downloads and checks an update (the updater checks the signature), reporting `selfupdate-progress {bytes,total}`.
async fn fetch(app: &AppHandle, u: &Update) -> tauri_plugin_updater::Result<Vec<u8>> {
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
/// starts again at the next check. JSON `{status: "ready", version, alone, at_close}` (`alone`: the app may relaunch by itself, `at_close`: it installs when it closes), `busy`, `none`, `off` or `error` with `detail`.
#[tauri::command]
pub async fn selfupdate_prefetch(app: AppHandle) -> String {
    // the start check tries the program it was given: a newer release kept here would replace it at close, and the next start would try that one
    if super::smoke::report_file().is_some() && std::env::var_os(TEST_ENDPOINT).is_none() {
        return off("build");
    }
    let (Some(d), Ok(at)) = (dir(&app), ready(&app)) else {
        return off("build");
    };
    if PREFETCHING.swap(true, Ordering::SeqCst) {
        return r#"{"status":"busy"}"#.to_string();
    }
    let out = prefetch(&app, &d, &at).await;
    PREFETCHING.store(false, Ordering::SeqCst);
    match out {
        Ok(Some(v)) => {
            let _ = app.emit("selfupdate-ready", serde_json::json!({"version": v}));
            let alone = at.alone() && !selfupdate::tried(&d, &v);
            serde_json::json!({"status": "ready", "version": v, "alone": alone, "at_close": super::selfupdate_quit::installs()})
        }
        Ok(None) => serde_json::json!({"status": "none"}),
        Err(e) => {
            selfupdate::log(&d, &format!("background download failed: {e}"));
            serde_json::json!({"status": "error", "detail": e})
        }
    }
    .to_string()
}

async fn prefetch(app: &AppHandle, d: &Path, at: &Place) -> Result<Option<String>, String> {
    let u = match newest(Some(d), || updater_for(app, at))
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
    pending::store(d, &u.version, &bytes, &u.raw_json).map_err(|e| e.to_string())?;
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

/// Downloads and checks the new version (progress as `selfupdate-progress` `{bytes, total}`), keeps a copy of this one, starts the watcher,
/// installs and closes: the watcher starts the new version (on Windows the installer does). JSON `{status: "restarting"}` or `error`.
#[tauri::command]
pub async fn selfupdate_install(app: AppHandle) -> String {
    relaunch(app, Mode::Click).await
}

pub(crate) async fn relaunch(app: AppHandle, mode: Mode) -> String {
    match install(&app, mode).await {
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

/// Who asked for the install.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Click,
    /// the app that closes (`selfupdate_quit.rs`): no watcher starts (the user starts the new version, and its guard takes over)
    Close,
    /// the app with no file open (`selfupdate_wait.rs`)
    Alone,
}

/// Only a click downloads: the app that closes and the one that relaunches by itself use a download already kept.
pub(crate) async fn install(app: &AppHandle, mode: Mode) -> Result<(), String> {
    let quit = mode == Mode::Close;
    let (Ok(at), Some(from), Some(d)) = (ready(app), running(), dir(app)) else {
        return Err("this installation cannot update itself".into());
    };
    let state = app.state::<Arc<State>>().inner().clone();
    let make = || {
        let state = state.clone();
        let b = updater_for(app, &at).on_before_exit(move || {
            state.cleanup();
            mzlab_desktop::crash_note::closed();
        });
        if quit {
            b.timeout(Duration::from_secs(10)) // the window is still there: a slow network must not hold it
        } else {
            b
        }
    };
    let kept = pending::build(&d).filter(|_| mode != Mode::Click && channel::on(&d));
    let found = match kept {
        Some(list) => make().build().and_then(|b| b.restore_update(list)),
        None if mode == Mode::Click => newest(Some(&d), make).await,
        None => match make().build() {
            Ok(b) => b.check().await, // what waits is a release
            Err(e) => Err(e),
        },
    };
    let Some(u) = found.map_err(|e| e.to_string())? else {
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
        None if mode != Mode::Click => return Err("no downloaded update is waiting".into()),
        None => fetch(app, &u).await.map_err(|e| e.to_string())?,
    };
    let backup = selfupdate::backup(&d, &from).map_err(|e| format!("copy of this version: {e}"))?;
    unquarantine(&backup);
    let staged = match at.way {
        Way::Zip => Some(
            place::program_of(bytes.clone())
                .and_then(|p| place::stage(&at.unit, &p))
                .map_err(|e| e.to_string())?,
        ),
        _ => None,
    };
    let t = Trial {
        from: u.current_version.clone(),
        to: u.version.clone(),
        unit: at.unit.clone(),
        backup,
        quit,
        staged,
    };
    selfupdate::begin(&d, &t).map_err(|e| e.to_string())?;
    selfupdate::log(&d, &format!("install {} over {}", t.to, t.from));
    selfupdate::note_tried(&d, &t.to);
    if let Err(e) = (!quit).then(|| start_watcher(&d, &t)).transpose() {
        selfupdate::abandon(&d);
        return Err(format!("watcher: {e}"));
    }
    if cfg!(windows) {
        pending::discard(&d, &u.version); // the installer runs and this process exits inside `put`
    }
    if let Err(e) = put(&d, &at, &u, bytes) {
        stop_watcher();
        selfupdate::abandon(&d);
        selfupdate::log(&d, &format!("install failed, nothing changed: {e}"));
        return Err(e); // the download stays for another try (a password not given, a disk that was full)
    }
    pending::discard(&d, &u.version);
    Ok(())
}

/// Puts the new version in its place, each way with its own tool.
fn put(d: &Path, at: &Place, u: &Update, bytes: Vec<u8>) -> Result<(), String> {
    let text = |e: io::Error| e.to_string();
    match at.way {
        Way::Zip => Ok(()), // already beside the program: the watcher renames it once this process has ended
        Way::Package => admin::install_deb(&bytes).map_err(text),
        Way::Move => {
            let mut note = |s: &str| selfupdate::log(d, s);
            selfupdate::swap::install_new(&at.unit, &bytes, &mut note).map_err(text)
        }
        Way::InPlace if at.asks && cfg!(target_os = "linux") => {
            let tmp = place::program_file(d, &bytes).map_err(text)?;
            let done = admin::put_file(&tmp, &at.unit).map_err(text);
            let _ = std::fs::remove_file(tmp);
            done
        }
        Way::InPlace => {
            // macOS: swap only `Contents/` inside the installed `.app`, so the Dock keeps its icon for the folder; on a failure the plugin installs, unless the archive itself was refused
            #[cfg(target_os = "macos")]
            if selfupdate::swap::try_install(d, &at.unit, &bytes)? {
                return Ok(());
            }
            u.install(bytes).map_err(|e| e.to_string())
        }
    }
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
