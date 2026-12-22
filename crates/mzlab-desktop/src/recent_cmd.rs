//! The recent list for the page: what the dialog, a drop, a double click outside the window or the Recent list itself opened is noted in `recent.json` (`mzlab_desktop::recent`),
//! and three commands give the list (names, never paths), open an entry again and empty it. App only.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use mzlab_desktop::recent::{Kind, Recent, View};
use mzlab_desktop::State;
use tauri::{AppHandle, Emitter, Manager};

use crate::pick::{register, PickedFile};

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

/// Notes what was opened (paths that are on the disk). A list that cannot be written is not worth an error.
pub(crate) fn note(app: &AppHandle, paths: &[PathBuf], kind: Kind) {
    let Some(d) = dir(app) else { return };
    let here: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
    let mut r = Recent::load(&d);
    r.add(here, kind, now());
    let _ = r.save(&d);
    crate::menu::refresh_recent(app);
}

/// The list as the page and the menu see it.
pub(crate) fn list(app: &AppHandle) -> Vec<View> {
    dir(app)
        .map(|d| Recent::load(&d).view(&|p: &Path| p.exists()))
        .unwrap_or_default()
}

/// The list for the start page: name, number of files, parent folder name, date, `missing`.
#[tauri::command]
pub(crate) fn recent_list(app: AppHandle) -> Vec<View> {
    list(&app)
}

/// Opens entry `i` again: its files get their numbers like a file of the dialog. A path that is gone is an error the page shows in the entry.
#[tauri::command]
pub(crate) fn recent_open(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    i: usize,
) -> Result<Vec<PickedFile>, String> {
    open_entry(&app, &state, i)
}

fn open_entry(app: &AppHandle, state: &State, i: usize) -> Result<Vec<PickedFile>, String> {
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
    let files = if kind == Kind::Folder {
        state
            .pick_folder(&paths[0])
            .map_err(|e| e.to_json())?
            .into_iter()
            .map(|(id, name, size)| PickedFile::new(id, name, size))
            .collect()
    } else {
        register(state, paths.clone())
    };
    note(app, &paths, kind);
    Ok(files)
}

/// File > Open Recent: the files go to the page like a drop (`recent-opened`, `recent-list.js`).
pub(crate) fn open_from_menu(app: &AppHandle, i: usize) {
    let state = app.state::<Arc<State>>();
    if let Ok(files) = open_entry(app, &state, i) {
        let _ = app.emit_to("main", "recent-opened", files);
    }
}

/// Removes entry `i` (a «not found» entry the user does not want any more).
#[tauri::command]
pub(crate) fn recent_remove(app: AppHandle, i: usize) {
    if let Some(d) = dir(&app) {
        let mut r = Recent::load(&d);
        if r.remove(i) {
            let _ = r.save(&d);
            crate::menu::refresh_recent(&app);
        }
    }
}

#[tauri::command]
pub(crate) fn recent_clear(app: AppHandle) {
    clear(&app);
}

pub(crate) fn clear(app: &AppHandle) {
    if let Some(d) = dir(app) {
        let mut r = Recent::load(&d);
        r.clear();
        let _ = r.save(&d);
    }
    crate::menu::refresh_recent(app);
}
