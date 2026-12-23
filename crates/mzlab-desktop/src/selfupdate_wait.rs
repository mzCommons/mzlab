//! «Install and restart» without cutting work (feature `app`): the page asks which jobs run (`selfupdate_busy`); with some it offers «Wait and install
//! when done» (`selfupdate_install_when_idle`, ends by itself when the last job ends, `selfupdate_wait_cancel` takes it back), «Install now» (the
//! jobs stop) or «Later». Every choice goes to the update log. The open files return through the store (`store.rs`), as after any restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mzlab_desktop::selfupdate;
use mzlab_desktop::State;
use tauri::{AppHandle, Emitter, Manager};

static WAITING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

fn note(app: &AppHandle, text: &str) {
    if let Some(d) = super::selfupdate_app::dir(app) {
        selfupdate::log(&d, text);
    }
}

fn jobs(app: &AppHandle) -> mzlab_desktop::busy::Jobs {
    app.state::<Arc<State>>().busy_jobs()
}

/// `{convert, index, flow, features, total, what}`: the jobs an install would stop.
#[tauri::command]
pub fn selfupdate_busy(app: AppHandle) -> String {
    jobs(&app).json().to_string()
}

/// The page chose «Install now» with jobs running: the choice is logged, then `selfupdate_install` runs.
#[tauri::command]
pub async fn selfupdate_install_now(app: AppHandle) -> String {
    let j = jobs(&app);
    if j.total() > 0 {
        note(&app, &format!("install now, stopping {}", j.describe()));
    }
    super::selfupdate_app::selfupdate_install(app).await
}

/// Waits (event `selfupdate-waiting` `{total}` each second) until no job runs, then installs. `{status: "cancelled"}` when the page took it back.
#[tauri::command]
pub async fn selfupdate_install_when_idle(app: AppHandle) -> String {
    if WAITING.swap(true, Ordering::SeqCst) {
        return r#"{"status":"waiting"}"#.to_string();
    }
    CANCEL.store(false, Ordering::SeqCst);
    note(
        &app,
        &format!("install when done, waiting for {}", jobs(&app).describe()),
    );
    let a = app.clone();
    let cancelled = tauri::async_runtime::spawn_blocking(move || loop {
        if CANCEL.load(Ordering::SeqCst) {
            return true;
        }
        let j = jobs(&a);
        if j.total() == 0 {
            return false;
        }
        let _ = a.emit("selfupdate-waiting", j.json());
        std::thread::sleep(Duration::from_secs(1));
    })
    .await
    .unwrap_or(true);
    WAITING.store(false, Ordering::SeqCst);
    if cancelled {
        note(&app, "wait for the jobs cancelled");
        return r#"{"status":"cancelled"}"#.to_string();
    }
    note(&app, "the jobs ended, installing");
    super::selfupdate_app::selfupdate_install(app).await
}

/// The app relaunches by itself: the page says that no file is open and nobody is at work, here the rest is checked. `{status: "restarting"}`, or
/// `{status: "held", why}` with nothing changed: `jobs`, `downloads`, `tried` (this version was already tried here), `place` (a password or another folder).
#[tauri::command]
pub async fn selfupdate_install_alone(app: AppHandle, version: String) -> String {
    let held = |why: &str| serde_json::json!({"status": "held", "why": why}).to_string();
    let Some(d) = super::selfupdate_app::dir(&app) else {
        return held("place");
    };
    if !super::selfupdate_here::here().is_ok_and(|p| p.alone()) {
        return held("place");
    }
    if selfupdate::tried(&d, &version) {
        return held("tried");
    }
    if WAITING.load(Ordering::SeqCst) || jobs(&app).total() > 0 {
        return held("jobs");
    }
    if mzlab_desktop::busy::downloads() > 0 {
        return held("downloads");
    }
    note(&app, "no file open, the app relaunches by itself");
    super::selfupdate_app::relaunch(app, super::selfupdate_app::Mode::Alone).await
}

/// «Later» while waiting: the install does not start.
#[tauri::command]
pub fn selfupdate_wait_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}
