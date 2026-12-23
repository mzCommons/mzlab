//! Commands of the folder of the data the user pointed at (`cartella-puntata-desktop.js`): choose it, name it, list it, open one row, forget it. The page only sees names and
//! paths relative to the folder; `folder.rs` lists and resolves them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mzlab_desktop::{dialog, folder, libraries, State};
use tauri::AppHandle;

use crate::blocking::blocking;
use crate::pick::{register, PickedFile};
use crate::{data_dir, save_config};

/// The folder of the data pointed at by the user (kept in `config.json`), if it still exists.
fn data_root(app: &AppHandle) -> Option<PathBuf> {
    let d = data_dir(app).ok()?;
    let p = PathBuf::from(libraries::read_config(&d).data?);
    p.is_dir().then_some(p)
}

fn folder_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// System dialog to point at the folder of the data; its name, None if the user cancels. The path stays in this side: the page only sees the name.
#[tauri::command]
pub(crate) async fn data_choose_dir(app: AppHandle) -> Result<Option<String>, String> {
    let dlg = dialog::at_desktop(&app);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let name = folder_name(&path);
    save_config(&app, |c| c.data = Some(path.to_string_lossy().into_owned()))?;
    Ok(Some(name))
}

/// Name of the remembered folder (None if there is none or it is gone).
#[tauri::command]
pub(crate) fn data_get_dir(app: AppHandle) -> Option<String> {
    data_root(&app).map(|p| folder_name(&p))
}

/// The compatible files of the remembered folder (`folder.rs`).
#[tauri::command]
pub(crate) async fn data_list(app: AppHandle) -> Vec<serde_json::Value> {
    blocking(move || {
        data_root(&app)
            .map(|r| folder::list(&r))
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// The stand-ins of one row of the list (path relative to the folder): numbered like the files of the system dialog, the engine reads them from the disk.
async fn data_row(
    app: AppHandle,
    state: &Arc<State>,
    path: String,
) -> Result<Vec<PickedFile>, String> {
    let st = state.clone();
    blocking(move || {
        let root = data_root(&app).ok_or("no folder")?;
        let full = folder::resolve(&root, &path).ok_or("bad path")?;
        Ok(register(&st, vec![full]))
    })
    .await?
}

/// Opens one file of the list.
#[tauri::command]
pub(crate) async fn data_register(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    path: String,
) -> Result<PickedFile, String> {
    data_row(app, state.inner(), path)
        .await?
        .pop()
        .ok_or_else(|| "cannot open".to_string())
}

/// Opens one folder dataset of the list (a .D, a Waters .raw): every file under it, named from the folder (`x.D/AcqData/MSScan.bin`), as a dropped folder.
#[tauri::command]
pub(crate) async fn data_register_folder(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    path: String,
) -> Result<Vec<PickedFile>, String> {
    data_row(app, state.inner(), path).await
}

#[tauri::command]
pub(crate) fn data_forget(app: AppHandle) -> Result<(), String> {
    save_config(&app, |c| c.data = None)
}
