//! The last session for the start page: the names of its files and of those that are gone (`session_last`), and one click that registers the files again like a dialog
//! (`session_reopen`, for a last session without its work: the page first asks the engine for both, `lr_session_back`). App only; the rules and the file are `mzlab_desktop::session_last`. The page gets names, never paths.

use std::path::Path;
use std::sync::Arc;

use mzlab_desktop::recent::Kind;
use mzlab_desktop::session_last::{Last, View};
use mzlab_desktop::session_work::{has_drawing, has_work};
use mzlab_desktop::State;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::blocking::blocking;
use crate::pick::{register, PickedFile};

fn load(app: &AppHandle) -> Last {
    crate::data_dir(app).map_or_else(|_| Last::default(), |d| Last::load(&d.join("sessione")))
    // the folder the engine keeps its store in (startup.rs)
}

#[derive(Serialize)]
pub(crate) struct Seen {
    #[serde(flatten)]
    view: View,
    /// its integrations, notes and panels are kept too
    work: bool,
    /// the drawing of a run that held no file is kept
    drawing: bool,
}

/// The files were closed on purpose: there is no last session to offer any more.
#[tauri::command]
pub(crate) async fn session_forget(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        app.state::<Arc<State>>()
            .forget_last()
            .map_err(|e| e.key.to_string())
    })
    .await?
}

/// Files of the last session still on the disk, and the names of those gone (the page lists the first, the tooltip of the button names the second).
#[tauri::command]
pub(crate) async fn session_last(app: AppHandle) -> Result<Seen, String> {
    blocking(move || {
        let kept =
            |has: fn(&Path) -> bool| crate::data_dir(&app).is_ok_and(|d| has(&d.join("sessione")));
        Seen {
            view: load(&app).view(&|p: &Path| p.exists()),
            work: kept(has_work),
            drawing: kept(has_drawing),
        }
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Reopened {
    files: Vec<PickedFile>,
    missing: Vec<String>,
}

/// Registers the files of the last session again, in their order, like a file of the dialog; the missing ones come back by name.
#[tauri::command]
pub(crate) async fn session_reopen(app: AppHandle) -> Result<Reopened, String> {
    blocking(move || {
        let last = load(&app);
        let exists = |p: &Path| p.exists();
        let paths = last.present(&exists);
        crate::recent_cmd::note(&app, &paths, Kind::File);
        Reopened {
            files: register(&app.state::<Arc<State>>(), paths),
            missing: last.view(&exists).missing,
        }
    })
    .await
}
