//! Install at close (feature `app`, on by default, no setting): when the app closes with a verified download already kept
//! (`selfupdate_pending`) and no job running, the new version is installed. Nothing starts it: the user does, and the old copy then guards it
//! (`selfupdate::guard`, a new version that does not boot goes back). With no download kept nothing is asked of the network. A file `no-install-on-quit` in the update folder turns it off.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::selfupdate_app::Mode;
use mzlab_desktop::selfupdate;
use mzlab_desktop::selfupdate_pending as pending;
use mzlab_desktop::State;
use tauri::{AppHandle, Manager, RunEvent};

/// A file with this name in the update folder turns the install at close off (no screen for it: on is the way the app works).
const OFF: &str = "no-install-on-quit";

fn is_on(dir: &Path) -> bool {
    !dir.join(OFF).exists()
}

/// May this installation change its version while it closes?
pub(crate) fn installs() -> bool {
    let portable = mzlab_desktop::portable::active().is_some();
    super::selfupdate_here::here().is_ok_and(|p| p.at_close(portable))
}

/// An exit was requested: `RunEvent::Exit` that follows has nothing left to do.
static REQUESTED: AtomicBool = AtomicBool::new(false);

/// Is this the moment to install? The request to exit, or the exit itself where nothing requested it: macOS ends the app so from the Dock and at
/// log out. A restart of the app itself is neither.
fn closing(event: &RunEvent, requested: &AtomicBool) -> bool {
    match event {
        RunEvent::ExitRequested { code, .. } => {
            requested.store(true, Ordering::SeqCst);
            *code != Some(tauri::RESTART_EXIT_CODE)
        }
        RunEvent::Exit => !requested.load(Ordering::SeqCst),
        _ => false,
    }
}

/// Called with every run event whose exit is not held (`quit_guard`: a question about unsaved work comes first, and its answer can be «stay»): on a
/// request to exit it installs a waiting update, if the switch is on and no job runs. Not when the app restarts itself (new web part): on
/// Windows the installer ends the process, so the app would close instead; the next close installs.
pub fn run_event(app: &AppHandle, event: &RunEvent) {
    if !closing(event, &REQUESTED) {
        return;
    }
    let Some(d) = super::selfupdate_app::dir(app).filter(|d| is_on(d) && pending::any(d)) else {
        return;
    };
    if !installs() {
        return; // a password, a stick or a move to another folder: only on the user's click
    }
    let jobs = app.state::<Arc<State>>().busy_jobs();
    if jobs.total() > 0 {
        selfupdate::log(&d, &format!("closing with {}: no install", jobs.describe()));
        return;
    }
    // a runtime of its own: this is the main thread, and on macOS the threads of the shared one can all be waiting for it (each answer to the
    // page asks the main thread), so the app stayed open for ever
    let done = tauri::async_runtime::TokioRuntime::new()
        .map_err(|e| e.to_string())
        .and_then(|rt| {
            let done = rt.block_on(super::selfupdate_app::install(app, Mode::Close));
            rt.shutdown_background(); // a name lookup still waiting must not hold the exit
            done
        });
    match done {
        Ok(()) => selfupdate::log(&d, "installed when the app closed"),
        Err(e) => selfupdate::log(&d, &format!("nothing installed at close: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exit_nobody_requested_installs_and_one_already_asked_does_not() {
        assert!(closing(&RunEvent::Exit, &AtomicBool::new(false)));
        assert!(!closing(&RunEvent::Exit, &AtomicBool::new(true)));
        assert!(!closing(&RunEvent::Ready, &AtomicBool::new(false)));
    }
}
