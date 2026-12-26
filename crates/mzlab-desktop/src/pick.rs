//! The files of the disk the page asks for: the system file dialog, a folder dialog for a dataset folder (an Agilent `.D`), and the files dropped on
//! the window. Each path is registered with the engine (`State::pick`) and the page gets only its number, name and size, never the path.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mzlab_desktop::dropped::Dropped;
use mzlab_desktop::recent::Kind;
use mzlab_desktop::{dialog, opening, State};
use serde::Serialize;

#[derive(Serialize, Clone)]
pub(crate) struct PickedFile {
    id: u32,
    name: String,
    size: u64,
    /// the error of a `.zip` that could not be opened (`{error_key, params}` as text)
    #[serde(skip_serializing_if = "Option::is_none")]
    err: Option<String>,
}

impl PickedFile {
    pub(crate) fn new(id: u32, name: String, size: u64) -> Self {
        Self {
            id,
            name,
            size,
            err: None,
        }
    }

    /// The stand-in of a path that could not be opened (id 0): the page tells the error in its own notice, like any other file that failed (`zip-open.js`).
    fn failed(p: &Path, e: &mzlab_core::Error) -> Self {
        Self {
            id: 0,
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            size: 0,
            err: Some(e.to_json()),
        }
    }
}

fn gone(p: &Path) -> mzlab_core::Error {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    mzlab_core::Error::new("err.file.gone").with("name", name)
}

fn files(v: Vec<(u32, String, u64)>) -> Vec<PickedFile> {
    v.into_iter()
        .map(|(id, name, size)| PickedFile::new(id, name, size))
        .collect()
}

/// Every file under the folder `dir`, those of its `.zip` archives too (`State::pick_tree`).
fn folder(state: &State, dir: &Path) -> mzlab_core::Result<Vec<PickedFile>> {
    let all = state.pick_tree(dir)?.into_iter().map(|r| match r {
        Ok((id, name, size)) => PickedFile::new(id, name, size),
        Err((zip, e)) => PickedFile::failed(&zip, &e),
    });
    Ok(all.collect())
}

/// The files of the paths the page gave. A folder gives every file under it, named from the folder's parent (the page groups the datasets, `CartCarica.give`); a `.zip`
/// is inflated first (`State::pick_zip`). A path that cannot be opened is a stand-in of its own name with `err`: nothing the user gave goes without an answer.
/// An `.imzML` brings its `.ibd` (`opening::with_image_half`).
/// Slow on a network disk or a large archive: call it off the thread of the window (`blocking.rs`).
pub(crate) fn register(state: &State, paths: Vec<PathBuf>) -> Vec<PickedFile> {
    let mut out = Vec::new();
    for p in opening::with_image_half(paths) {
        let got = if p.is_dir() {
            folder(state, &p)
        } else if opening::is_zip(&p) {
            state.pick_zip(&p).map(files)
        } else {
            state
                .pick(p.clone())
                .map(|(id, f)| files(vec![(id, f.name, f.size)]))
        };
        match got {
            Ok(v) => out.extend(v),
            // moved, deleted, or its disk is away
            Err(_) if !p.exists() => out.push(PickedFile::failed(&p, &gone(&p))),
            Err(e) => out.push(PickedFile::failed(&p, &e)),
        }
    }
    out
}

/// System file dialog (`dam`: only `.dam` files; otherwise every single-file format of the readers' registry).
#[tauri::command]
pub(crate) async fn pick_files(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    dam: bool,
) -> Result<Vec<PickedFile>, String> {
    let dlg = dialog::at_desktop(&app);
    let dlg = if dam {
        dlg.add_filter("DAM", &["dam", "DAM"])
    } else {
        let exts = opening::dialog_extensions();
        let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
        dlg.add_filter("Data files", &refs)
    };
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_files())
        .await
        .map_err(|e| e.to_string())?;
    let paths: Vec<PathBuf> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .collect();
    let st = state.inner().clone();
    crate::blocking::blocking(move || {
        crate::recent_cmd::note(&app, &paths, Kind::File);
        register(&st, paths)
    })
    .await
}

/// System folder dialog for a dataset folder (the reference MS2 of the Flow parent card, an Agilent `.D`): every file under it, named by its path
/// from the folder's parent (`x.D/AcqData/MSScan.bin`, as `webkitRelativePath`); empty if the user cancels.
#[tauri::command]
pub(crate) async fn pick_folder(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<PickedFile>, String> {
    let dlg = dialog::at_desktop(&app);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(dir) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(Vec::new());
    };
    crate::recent_cmd::note(&app, std::slice::from_ref(&dir), Kind::Folder);
    let st = state.inner().clone();
    crate::blocking::blocking(move || folder(&st, &dir))
        .await?
        .map_err(|e| e.to_json())
}

/// Files dropped on the window (the webview gives paths, not `File` objects): only the paths the native drop event noted (`Dropped`), each once.
#[tauri::command]
pub(crate) async fn register_paths(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    dropped: tauri::State<'_, Dropped>,
    paths: Vec<String>,
) -> Result<Vec<PickedFile>, String> {
    let (paths, st) = (dropped.take(paths), state.inner().clone());
    crate::blocking::blocking(move || {
        crate::recent_cmd::note(&app, &paths, Kind::File);
        register(&st, paths)
    })
    .await
}

/// The native drop event of any window: its paths are the only ones `register_paths` takes.
pub(crate) fn on_drop(w: &tauri::Window, e: &tauri::WindowEvent) {
    use tauri::Manager;
    if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = e {
        w.state::<Dropped>().note(paths.iter().cloned());
    }
}
