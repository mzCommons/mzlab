//! Quit guard: Cmd+Q and the app menu (`menu.rs` closes the window) and a last window close all end in `RunEvent::ExitRequested`, which never reaches the page's
//! `onCloseRequested`. While the page holds unsaved work (`quit_guard(true)`) the exit is held and the page is asked (`quit-requested`);
//! its answer «go on» is `quit_confirmed`, then the page destroys the window and the exit goes through. Coded exits (updates) are never held.
//! macOS: a quit from the Dock or at log out comes through `quit_mac.rs`, with the same questions.
//! A second reason: a running job (conversion, index build, feature or Flow run, counted in the engine, `busy.rs`). That one is asked first, as
//! `quit-jobs`, also by the close button, while the window is still there (`WindowEvent::CloseRequested`); «Quit» is `quit_jobs_ok` and the page closes the window again, so the drawing question (if any) follows.
use mzlab_desktop::busy::quit_hold::{close_asks, must_hold, Hold};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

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

/// Approval covers the automatic reclose. Cancelling the drawing prompt revokes it.
/// A missing argument is the original Quit action from the jobs dialog.
#[tauri::command]
pub fn quit_jobs_ok(on: Option<bool>) {
    JOBS_OK.store(on.unwrap_or(true), Ordering::SeqCst);
}

/// The jobs the engine is running now (none when the engine is not up yet).
fn jobs_now(app: &AppHandle) -> mzlab_desktop::busy::Jobs {
    app.try_state::<Arc<mzlab_desktop::State>>()
        .map(|s| s.busy_jobs())
        .unwrap_or_default()
}

/// Asks about the running jobs when the last window is being closed; true = asked, the window stays.
fn ask_on_close(app: &AppHandle) -> bool {
    let jobs = jobs_now(app);
    let ask = close_asks(
        CONFIRMED.load(Ordering::SeqCst),
        app.webview_windows().len(),
        jobs.total(),
        JOBS_OK.load(Ordering::SeqCst),
    );
    if ask {
        let _ = app.emit("quit-jobs", jobs.json());
    }
    ask
}

/// The page is about to destroy the window after a close request (`dirty-registry.js`): true = the question about the jobs is open, it must not.
#[tauri::command]
pub fn quit_jobs_ask(app: AppHandle) -> bool {
    ask_on_close(&app)
}

/// `true` when this event is a close or an exit held for a question.
pub fn run_event(app: &AppHandle, event: &RunEvent) -> bool {
    if let RunEvent::WindowEvent {
        event: WindowEvent::CloseRequested { api, .. },
        ..
    } = event
    {
        let asked = ask_on_close(app);
        if asked {
            api.prevent_close();
        }
        return asked;
    }
    let RunEvent::ExitRequested { code, api, .. } = event else {
        return false;
    };
    let held = ask(app, code.is_none());
    if held {
        api.prevent_exit();
    }
    held
}

/// A quit that the system asks for (`quit_mac.rs`): true = the page asks, the app stays.
#[cfg(target_os = "macos")]
pub fn ask_on_quit(app: &AppHandle) -> bool {
    ask(app, true)
}

/// Sends the question that this exit needs, if any; true = asked.
fn ask(app: &AppHandle, user_quit: bool) -> bool {
    let jobs = jobs_now(app);
    let held = must_hold(
        GUARD.load(Ordering::SeqCst),
        CONFIRMED.load(Ordering::SeqCst),
        user_quit,
        app.webview_windows().len(),
        jobs.total(),
        JOBS_OK.load(Ordering::SeqCst),
    );
    match held {
        Hold::No => return false,
        Hold::Jobs => {
            let _ = app.emit("quit-jobs", jobs.json());
        }
        Hold::Drawing => {
            let _ = app.emit("quit-requested", ());
        }
    }
    true
}
