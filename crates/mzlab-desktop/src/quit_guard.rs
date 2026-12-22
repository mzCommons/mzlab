//! Quit guard: Cmd+Q, the app menu and a last window close all end in `RunEvent::ExitRequested`, which never reaches the page's
//! `onCloseRequested`. While the page holds unsaved work (`quit_guard(true)`) the exit is held and the page is asked (`quit-requested`);
//! its answer «go on» is `quit_confirmed`, then the page destroys the window and the exit goes through. Coded exits (updates) are never held.
//! A second reason: a running job (conversion, index build, feature or Flow run, counted in the engine, `busy.rs`). That one is asked first, as
//! `quit-jobs`; «Quit» is `quit_jobs_ok` and the page closes the window again, so the drawing question (if any) follows.
use mzlab_desktop::busy::quit_hold::{must_hold, Hold};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

static GUARD: AtomicBool = AtomicBool::new(false);
static CONFIRMED: AtomicBool = AtomicBool::new(false);
static JOBS_OK: AtomicBool = AtomicBool::new(false);

/// The page says whether it holds work that a quit would lose.
#[tauri::command]
pub fn quit_guard(on: bool) {
    GUARD.store(on, Ordering::SeqCst);
}

/// The user chose to leave (saved, or without saving): the next exit is not held.
#[tauri::command]
pub fn quit_confirmed() {
    CONFIRMED.store(true, Ordering::SeqCst);
}

/// The user chose to quit with jobs running: they are not asked again; the page closes the window and the other question (a drawing) follows.
#[tauri::command]
pub fn quit_jobs_ok() {
    JOBS_OK.store(true, Ordering::SeqCst);
}

/// The jobs the engine is running now (none when the engine is not up yet).
fn jobs_now(app: &AppHandle) -> mzlab_desktop::busy::Jobs {
    app.try_state::<Arc<mzlab_desktop::State>>()
        .map(|s| s.busy_jobs())
        .unwrap_or_default()
}

/// `true` when this event is an exit held for a question.
pub fn run_event(app: &AppHandle, event: &RunEvent) -> bool {
    let RunEvent::ExitRequested { code, api, .. } = event else {
        return false;
    };
    let jobs = jobs_now(app);
    let held = must_hold(
        GUARD.load(Ordering::SeqCst),
        CONFIRMED.load(Ordering::SeqCst),
        code.is_none(),
        app.webview_windows().len(),
        jobs.total(),
        JOBS_OK.load(Ordering::SeqCst),
    );
    match held {
        Hold::No => return false,
        Hold::Jobs => {
            api.prevent_exit();
            let _ = app.emit("quit-jobs", jobs.json());
        }
        Hold::Drawing => {
            api.prevent_exit();
            let _ = app.emit("quit-requested", ());
        }
    }
    true
}
