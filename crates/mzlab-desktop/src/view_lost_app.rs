//! Hooks of `view_lost.rs`: each system says in its own way that the process of the page ended. The page is loaded again (the engine still has the files) and says
//! so once (`view_back`, `view-back.js`); a page that keeps ending gets a message of the system and the app closes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use mzlab_desktop::crash_note;
use mzlab_desktop::view_lost::{Act, Ends};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

static ENDS: Mutex<Ends> = Mutex::new(Ends::new());
static BACK: AtomicBool = AtomicBool::new(false);

/// Asked by the page at its start: true once after a page that was lost.
#[tauri::command]
pub fn view_back() -> bool {
    BACK.swap(false, Ordering::SeqCst)
}

/// The notes of the runs that ended by an error, for the bug report (`bug-report-dati.js`).
#[tauri::command]
pub fn crash_notes() -> Vec<String> {
    crash_note::last()
}

/// The process of the page ended (`why`): what the hook of the system must do now. `GiveUp` is already under way.
fn lost(app: &AppHandle, why: &str) -> Act {
    let act = ENDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .page(Instant::now());
    mzlab_cli::stderr::put(format_args!(
        "mzlab: the process of the page ended ({why}): {act:?}\n"
    ));
    crash_note::add(&format!("the process of the page ended ({why})"));
    // the work the dead page held is gone: a quit must not wait for its answer
    crate::quit_guard::quit_guard(false);
    match act {
        Act::GiveUp => give_up(app),
        _ => BACK.store(true, Ordering::SeqCst),
    }
    act
}

fn give_up(app: &AppHandle) {
    close(app, "The window stopped working several times in a row, so mzLab closes. Your data files are safe. Open mzLab again and use «Reopen last session».");
}

/// Asked by `shim/start-again.js`: a file of the page (`what`) did not come at any of its starts.
#[tauri::command]
pub fn page_missing(app: AppHandle, what: String) {
    mzlab_cli::stderr::put(format_args!("mzlab: the page did not get {what}\n"));
    crash_note::add("the page did not get one of its files");
    close(&app, "mzLab could not load its own window, so it closes. Your data files are safe. Open mzLab again. If it happens again, install mzLab again.");
}

fn close(app: &AppHandle, why: &str) {
    let end = app.clone();
    app.dialog()
        .message(why)
        .title("mzLab")
        .kind(MessageDialogKind::Error)
        .show(move |_| end.exit(1));
}

#[cfg(target_os = "macos")]
pub fn on_mac(view: &tauri::Webview) {
    if lost(tauri::Manager::app_handle(view), "ended") != Act::GiveUp {
        let _ = view.reload();
    }
}

#[cfg(target_os = "linux")]
pub fn watch(app: &AppHandle, view: &webkit2gtk::WebView) {
    use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebViewExt};
    let app = app.clone();
    view.connect_web_process_terminated(move |v, why| {
        let act = lost(&app, &format!("{why:?}"));
        if act == Act::ReloadPlain {
            if let Some(s) = v.settings() {
                s.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
            }
        }
        if act != Act::GiveUp {
            v.reload();
        }
    });
}

#[cfg(windows)]
pub fn watch(app: &AppHandle, view: &tauri::webview::PlatformWebview) -> windows::core::Result<()> {
    use mzlab_desktop::view_lost::restarts;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    };
    use webview2_com::ProcessFailedEventHandler;
    let (app, start) = (app.clone(), Instant::now());
    let on_end = ProcessFailedEventHandler::create(Box::new(move |view, args| {
        let (Some(view), Some(args)) = (view, args) else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        // SAFETY: both objects are alive for the length of the event, on the thread of the window
        unsafe { args.ProcessFailedKind(&mut kind)? };
        match kind {
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                if lost(&app, "render process") != Act::GiveUp {
                    // SAFETY: as above
                    unsafe { view.Reload()? };
                }
            }
            // the web view is closed for good with its browser
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                mzlab_cli::stderr::put(format_args!("mzlab: the browser process ended\n"));
                crash_note::add("the browser process ended");
                crate::quit_guard::quit_guard(false);
                if restarts(start.elapsed()) {
                    app.request_restart();
                } else {
                    give_up(&app);
                }
            }
            // graphics, helper and frame processes come back by themselves; a slow page is not a dead one
            _ => {}
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: called on the thread of the window with the live objects that Tauri hands over
    unsafe {
        view.controller()
            .CoreWebView2()?
            .add_ProcessFailed(&on_end, &mut token)
    }
}
