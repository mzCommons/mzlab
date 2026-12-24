//! The recent list for the page: what the dialog, a drop, a double click outside the window or the Recent list itself opened is noted in `recent.json` (`mzlab_desktop::recent`),
//! and three commands give the list (names, never paths), open an entry again and empty it. App only.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use mzlab_desktop::recent::{Kind, Recent, View};
use mzlab_desktop::State;
use tauri::{AppHandle, Emitter, Manager};

use crate::blocking::blocking;
use crate::pick::{register, PickedFile};

#[path = "recent_os.rs"]
mod recent_os;
#[path = "session_cmd.rs"]
pub(crate) mod session_cmd;

fn dir(app: &AppHandle) -> Option<PathBuf> {
    crate::data_dir(app).ok()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// One change of `recent.json` at a time: the commands run on several threads.
static CHANGE: Mutex<()> = Mutex::new(());

fn change(d: &Path, f: impl FnOnce(&mut Recent)) {
    let _one = CHANGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = Recent::load(d);
    f(&mut r);
    let _ = r.save(d);
}

/// Notes what was opened (paths that are on the disk). A list that cannot be written is not worth an error.
pub(crate) fn note(app: &AppHandle, paths: &[PathBuf], kind: Kind) {
    let Some(d) = dir(app) else { return };
    let here: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
    if here.is_empty() {
        return;
    }
    let shown = here.clone();
    change(&d, |r| r.add(here, kind, now()));
    let _ = app.emit_to("main", "recent-changed", ()); // the list on the start page follows
    crate::menu::refresh_recent(app);
    in_system(app, move || recent_os::note(&shown));
}

/// The system's list of the app (Dock, jump list) follows ours, on the main thread as macOS wants it; never in portable mode.
fn in_system(app: &AppHandle, f: impl FnOnce() + Send + 'static) {
    if mzlab_desktop::portable::active().is_none() {
        let _ = app.run_on_main_thread(f);
    }
}

/// The list as the page and the menu see it.
pub(crate) fn list(app: &AppHandle) -> Vec<View> {
    dir(app)
        .map(|d| Recent::load(&d).view(&|p: &Path| p.exists()))
        .unwrap_or_default()
}

/// The list for the start page: name, number of files, parent folder name, date, `missing`.
#[tauri::command]
pub(crate) async fn recent_list(app: AppHandle) -> Result<Vec<View>, String> {
    // asks the disk about every path: a network disk that does not answer must not hold the window
    blocking(move || list(&app)).await
}

/// Opens entry `i` again: its files get their numbers like a file of the dialog. A path that is gone is an error the page shows in the entry.
#[tauri::command]
pub(crate) async fn recent_open(app: AppHandle, i: usize) -> Result<Vec<PickedFile>, String> {
    blocking(move || open_entry(&app, i)).await?
}

fn open_entry(app: &AppHandle, i: usize) -> Result<Vec<PickedFile>, String> {
    let d = dir(app).ok_or("no data folder")?;
    let r = Recent::load(&d);
    let paths = r.paths(i).ok_or("no such entry")?.to_vec();
    if paths.iter().any(|p| !p.exists()) {
        return Err("missing".into());
    }
    let kind = if paths.len() == 1 && paths[0].is_dir() {
        Kind::Folder
    } else {
        Kind::File
    };
    let files = register(&app.state::<Arc<State>>(), paths.clone());
    note(app, &paths, kind);
    Ok(files)
}

/// File > Open Recent: the files go to the page like a drop (`recent-opened`, `recent-list.js`).
pub(crate) fn open_from_menu(app: &AppHandle, i: usize) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || match open_entry(&app, i) {
        Ok(files) => {
            let _ = app.emit_to("main", "recent-opened", files);
        }
        Err(_) => crate::menu::refresh_recent(&app), // gone since the menu was drawn: its entry turns grey
    });
}

/// Removes entry `i` (a «not found» entry the user does not want any more).
#[tauri::command]
pub(crate) fn recent_remove(app: AppHandle, i: usize) {
    if let Some(d) = dir(&app) {
        change(&d, |r| {
            r.remove(i);
        });
        crate::menu::refresh_recent(&app);
    }
}

#[tauri::command]
pub(crate) fn recent_clear(app: AppHandle) {
    clear(&app);
}

pub(crate) fn clear(app: &AppHandle) {
    if let Some(d) = dir(app) {
        change(&d, Recent::clear);
    }
    crate::menu::refresh_recent(app);
    in_system(app, recent_os::clear);
}
