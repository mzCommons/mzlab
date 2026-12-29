//! Files opened from outside the window and the notice «make mzLab the default app?»: the glue between Tauri and `opening.rs` (single instance, the command line,
//! `RunEvent::Opened` on macOS) and the commands the page calls (`predefinito.js`). The rules are in `opening.rs`.

use super::{data_dir, register, save_config, PickedFile};
use mzlab_desktop::assoc::{self, Standing, Table};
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
            ask && standing(app) == Standing::Other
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
    assoc::standing_of(assoc_os::seen(&app.config().identifier).ok().as_deref())
}

/// The groups of file types and who opens them now. With `start` the page says it has just started, and the answer is `due`: the question
/// «Open data files with mzLab» is due (never when mzLab already opens the usual files, or the system gives no answer).
#[tauri::command(async)]
pub fn assoc_get(app: AppHandle, start: Option<bool>) -> Result<serde_json::Value, String> {
    if start == Some(true) {
        return Ok(serde_json::json!({ "due": started(&app) }));
    }
    let seen = assoc_os::seen(&app.config().identifier)?;
    serde_json::to_value(assoc::table(assoc_os::SYSTEM, &seen, None)).map_err(|e| e.to_string())
}

/// Counts the start once per process (a reload of the page is not another start) and says whether the question is due.
fn started(app: &AppHandle) -> bool {
    static COUNTED: AtomicBool = AtomicBool::new(false);
    if COUNTED.swap(true, Ordering::Relaxed) {
        return false;
    }
    let Ok(d) = data_dir(app) else {
        return false;
    };
    let mut c = libraries::read_config(&d);
    if c.risposta == Some(NoticeAnswer::Yes) {
        assoc_os::follow();
    }
    let due = opening::record_launch(&mut c);
    let _ = libraries::write_config(&d, &c);
    due && standing(app) == Standing::Other
}

/// A button of the window. "on" and "off" turn the groups `ids` and give the new table; the others change no type: "mai" (never ask again), "no" (not now: the
/// counter goes on), "settings" (Windows: the page of mzLab in the default apps).
#[tauri::command(async)]
pub fn assoc_answer(
    app: AppHandle,
    answer: String,
    ids: Option<Vec<String>>,
) -> Result<Option<Table>, String> {
    match answer.as_str() {
        "on" | "off" => {
            return turn(&app, &ids.unwrap_or_default(), answer == "on").map(Some);
        }
        "mai" => save_config(&app, |c| {
            opening::answer_notice(c, Some(NoticeAnswer::Never))
        })?,
        "no" => {}
        "settings" => assoc_os::open_settings()?,
        _ => return Err("bad answer".into()),
    }
    Ok(None)
}

/// Turns the groups on or off. A choice made here also ends the question.
fn turn(app: &AppHandle, ids: &[String], on: bool) -> Result<Table, String> {
    let id = &app.config().identifier;
    let dir = data_dir(app).map_err(|e| e.detail)?;
    let mut before = libraries::read_config(&dir).opened_by;
    let done = assoc_os::set(id, &assoc::kinds_of(ids), on, &mut before);
    // kept also after an error: some types may have changed hands
    save_config(app, |c| {
        c.opened_by = before;
        opening::answer_notice(c, Some(NoticeAnswer::Yes));
    })?;
    done?;
    let seen = assoc_os::seen(id)?;
    Ok(assoc::table(assoc_os::SYSTEM, &seen, Some((ids, on))))
}

/// Asks again at the next file opened from outside: only a page older than the window of the file types calls it.
#[tauri::command]
pub fn assoc_reset(app: AppHandle) -> Result<(), String> {
    save_config(&app, |c| {
        c.risposta = None;
        c.aperture = 0;
    })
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
