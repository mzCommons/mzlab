//! The trial of an updated web part, seen from the window (`update::trial` holds the logic): while a trial is open the page is
//! probed once a second; the engine booted confirms it, a start failure shown by the page (`qqFailed`) puts the previous version back
//! and restarts. The probe is injected from here, so it works with any web part, also one older than this code. Commands for the
//! settings: `prev_state` (version to go back to, a return made at the last start) and `prev_restore` (manual return).

use super::data_dir;
use mzlab_desktop::update::trial;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};

// `MZLAB_LR` is set by browser.js once the engine has booted (the "engine ready" mark); `qqFailed` once the start has failed for good
const PROBE: &str = r#"(() => {
  if (window.__updProbe || !window.__TAURI__) return;
  const say = (ok, detail) => { window.__updProbe = 1; window.__TAURI__.core.invoke('trial_report', { ok, detail }); };
  if (window.qqFailed) say(false, String(window.qqFailed));
  else if (window.MZLAB_LR) say(true, '');
})()"#;

/// How long the page is probed; a trial still open after it is decided by the count of starts (`trial::on_start`).
const PROBE_SECS: u64 = 180;

/// Starts the probe when a trial is open.
pub fn start(win: &WebviewWindow) {
    // the start check (MZLAB_SMOKE, smoke.rs) reports a failure itself: a return and restart would apply MZLAB_SMOKE_WEB again
    if std::env::var_os("MZLAB_SMOKE").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let open = data_dir(win.app_handle())
        .ok()
        .is_some_and(|d| trial::pending(&d).is_some());
    if !open {
        return;
    }
    let win = win.clone();
    std::thread::spawn(move || {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(PROBE_SECS) {
            let done = data_dir(win.app_handle())
                .ok()
                .is_none_or(|d| trial::pending(&d).is_none());
            if done {
                return;
            }
            let _ = win.eval(PROBE);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Answer of the probe: `ok` ends the trial; a failure goes back to the previous version and restarts the app.
#[tauri::command]
pub fn trial_report(app: AppHandle, ok: bool, detail: String) {
    let Ok(data) = data_dir(&app) else {
        return;
    };
    if trial::pending(&data).is_none() {
        return;
    }
    if ok {
        trial::confirm(&data);
    } else {
        mzlab_cli::stderr::put(format_args!("mzlab: the updated web part did not start ({detail}): going back to the previous version\n"));
        if trial::roll_back(&data, "failed").is_some() {
            // a new program is on trial too, and its watcher takes an end for a failure: the page of that program is loaded in the open window
            let new_program = super::selfupdate_app::dir(&app)
                .is_some_and(|d| mzlab_desktop::selfupdate::trial(&d).is_some());
            if new_program && !data.join("web").exists() {
                for w in app.webview_windows().values() {
                    let _ = w.eval("location.reload()");
                }
                return;
            }
            mzlab_desktop::crash_note::closed();
            app.restart();
        }
    }
}

/// `{prev, rolled}`: the version the settings can go back to (or null), and the return made since the last call (or null; given once).
#[tauri::command]
pub fn prev_state(app: AppHandle) -> String {
    let data = data_dir(&app).ok();
    let prev = data.as_deref().and_then(trial::previous).map(|p| p.version);
    let rolled = data.as_deref().and_then(trial::take_rolled);
    serde_json::json!({ "prev": prev, "rolled": rolled }).to_string()
}

/// Manual return to the previous version: `{status:"ready", from, to}` (the page offers the restart) or `{status:"none"}`.
#[tauri::command]
pub fn prev_restore(app: AppHandle) -> String {
    match data_dir(&app)
        .ok()
        .and_then(|d| trial::roll_back(&d, "manual"))
    {
        Some(r) => serde_json::json!({ "status": "ready", "from": r.from, "to": r.to }).to_string(),
        None => r#"{"status":"none"}"#.to_string(),
    }
}
