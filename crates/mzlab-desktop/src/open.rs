//! Files opened from outside the window and the notice «make mzLab the default app?»: the glue between Tauri and `opening.rs` (single instance, the command line,
//! `RunEvent::Opened` on macOS) and the commands the page calls (`predefinito.js`). The rules are in `opening.rs`.

use super::{data_dir, register, save_config, PickedFile};
use mzlab_desktop::assoc::{Applied, Standing};
use mzlab_desktop::assoc_os;
use mzlab_desktop::libraries;
use mzlab_desktop::opening::{self, NoticeAnswer, Pending};
use mzlab_desktop::recent::Kind;
use mzlab_desktop::State;
use serde::Serialize;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

/// The files that arrived from outside (double click, «Open with», a second launch) and whether the notice «make mzLab the default app?» is due.
#[derive(Serialize)]
pub struct Opened {
    pub files: Vec<PickedFile>,
    /// Drawing files (`.ket`) read here: the page loads them into the drawing editor (nothing is written back by the app).
    pub drawings: Vec<Drawing>,
    pub ask: bool,
    /// Names of `.scan` files that cannot be opened (no `.wiff` beside them, or not a `.wiff.scan`): the page says why with a translated notice.
    pub refused: Vec<String>,
}

/// A `.ket` handed over by the system: its name and text, or why it could not be read.
#[derive(Serialize)]
pub struct Drawing {
    pub name: String,
    pub text: Option<String>,
    pub error: Option<String>,
}

/// Larger than any drawing: a huge file is refused, not read.
const MAX_KET: u64 = 32 << 20;

fn read_drawing(p: &std::path::Path) -> Drawing {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let r = std::fs::metadata(p)
        .map_err(|e| e.to_string())
        .and_then(|m| {
            if m.len() > MAX_KET {
                Err("the file is too large for a drawing".to_string())
            } else {
                Ok(())
            }
        })
        .and_then(|()| std::fs::read_to_string(p).map_err(|e| e.to_string()));
    match r {
        Ok(text) => Drawing {
            name,
            text: Some(text),
            error: None,
        },
        Err(e) => Drawing {
            name,
            text: None,
            error: Some(e),
        },
    }
}

/// The page empties the queue when it is ready (`desktop-shim.js`): the files get their numbers like those of the system dialog.
#[tauri::command]
pub async fn take_opened(app: AppHandle) -> Result<Opened, String> {
    super::blocking::blocking(move || opened(&app)).await
}

/// The page starts again (`shim/start-again.js`): the files it took at the start it did not finish wait for the next one.
#[tauri::command]
pub fn page_again(app: AppHandle) {
    app.state::<Pending>().put_back();
}

/// Reads the disk (an archive is inflated here), so never on the thread of the window.
fn opened(app: &AppHandle) -> Opened {
    let (state, pending) = (app.state::<Arc<State>>(), app.state::<Pending>());
    // one queue and one path for everything: data files and folders go where File > Open and drag and drop put them, drawings to the editor
    let (draw, data): (Vec<PathBuf>, Vec<PathBuf>) = pending
        .take()
        .into_iter()
        .partition(|p| opening::is_drawing(p));
    let refused = pending.take_refused();
    let drawings: Vec<Drawing> = draw.iter().map(|p| read_drawing(p)).collect();
    crate::recent_cmd::note(app, &data, Kind::File); // like a drop; a drawing is not a data file
    let files = register(&state, data);
    let ask = !(files.is_empty() && drawings.is_empty())
        && data_dir(app).is_ok_and(|d| {
            let mut c = libraries::read_config(&d);
            let ask = opening::record_opening(&mut c);
            let _ = libraries::write_config(&d, &c);
            ask && standing(app) != Standing::Default
        });
    Opened {
        files,
        drawings,
        ask,
        refused,
    }
}

/// Queues files from outside and tells the page (which may not be loaded yet: then it takes them at start). The window comes to the front even with nothing to
/// open: starting the app again is how a user looks for a window that is minimised or behind the others.
fn hand_over(app: &AppHandle, plan: opening::Plan) {
    if !plan.refused.is_empty() || !plan.files.is_empty() {
        app.state::<Pending>().push_refused(plan.refused);
        app.state::<Pending>().push(plan.files);
        let _ = app.emit("mzlab-open", ());
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn standing(app: &AppHandle) -> Standing {
    assoc_os::standing(&app.config().identifier)
}

/// The notice and the setting: `{answer, count}` as kept in `config.json` (the answer is "si", "mai" or null) and whether mzLab already opens these files
/// (`standing`: "default", "other" or "unknown"). With `start` the page says it has just started: the start is counted once per process (a reload of the page is not
/// another start) and `due` tells whether the question is due now (never when mzLab already opens the files).
#[tauri::command]
pub fn assoc_get(app: AppHandle, start: Option<bool>) -> serde_json::Value {
    static COUNTED: AtomicBool = AtomicBool::new(false);
    let dir = data_dir(&app);
    let mut c = dir
        .as_ref()
        .map(|d| libraries::read_config(d))
        .unwrap_or_default();
    let first = start == Some(true) && !COUNTED.swap(true, Ordering::Relaxed);
    if first && c.risposta == Some(NoticeAnswer::Yes) {
        assoc_os::follow();
    }
    let standing = standing(&app);
    let mut due = false;
    if first {
        due = opening::record_launch(&mut c) && standing != Standing::Default;
        if let Ok(d) = &dir {
            let _ = libraries::write_config(d, &c);
        }
    }
    serde_json::json!({ "answer": c.risposta, "count": c.aperture, "standing": standing, "due": due })
}

/// The answer to the notice: "si" (does the setting for the system, as far as it lets a program do it: `assoc_os.rs`, and tells what was done), "mai" (never ask again)
/// or "no" (not now: the counter goes on). "si" and "mai" end the notice.
#[tauri::command]
pub async fn assoc_answer(app: AppHandle, answer: String) -> Result<Applied, String> {
    let r = match answer.as_str() {
        "si" => Some(NoticeAnswer::Yes),
        "mai" => Some(NoticeAnswer::Never),
        "no" => None,
        _ => return Err("bad answer".into()),
    };
    save_config(&app, |c| opening::answer_notice(c, r))?;
    if r != Some(NoticeAnswer::Yes) {
        return Ok(Applied::default());
    }
    let id = app.config().identifier.clone();
    tauri::async_runtime::spawn_blocking(move || assoc_os::apply(&id))
        .await
        .map_err(|e| e.to_string())
}

/// The setting «ask again»: forgets the answer, so the next file opened from outside asks.
#[tauri::command]
pub fn assoc_reset(app: AppHandle) -> Result<(), String> {
    save_config(&app, opening::ask_again)
}

/// Registered first: a second launch (double click on a file with the app open) gives its arguments to this window and exits.
pub fn single_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_single_instance::init(|app, args, cwd| {
        let cwd = PathBuf::from(cwd);
        hand_over(
            app,
            opening::plan_from_args(args.get(1..).unwrap_or_default(), Some(&cwd)),
        );
    })
}

/// A file given on the command line (Windows, Linux: double click with the app closed) waits for the page.
pub fn queue_command_line(app: &AppHandle) {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect(); // `args` panics on a name that is not UTF-8
    let plan = opening::plan_from_args(&args, None);
    app.state::<Pending>().push_refused(plan.refused);
    app.state::<Pending>().push(plan.files);
}

/// macOS gives the files of a double click (or «Open with») as events, also with the app already open.
#[allow(unused_variables)]
pub fn run_event(app: &AppHandle, event: &tauri::RunEvent) {
    #[cfg(target_os = "macos")]
    if let tauri::RunEvent::Opened { urls } = event {
        hand_over(
            app,
            opening::plan_from_paths(urls.iter().filter_map(|u| u.to_file_path().ok())),
        );
    }
}
