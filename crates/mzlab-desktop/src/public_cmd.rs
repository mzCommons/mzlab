//! «Open link» of the start page in the app (docs/agenti/public-link.md): the list and the files of a public record come through the engine of `mzlab-cli file fetch`,
//! so MassIVE, which a browser cannot read, works here too. The files are kept in the Downloads folder of the user and opened from there, like files of the dialog.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mzlab_cli::fetch_cmd::net::{list, save_in, Web};
use mzlab_core::publink::Record;
use mzlab_core::Error;
use mzlab_desktop::recent::Kind;
use mzlab_desktop::{export_saved, State};
use tauri::{Emitter, Manager};

use crate::blocking::blocking;
use crate::pick::{register, PickedFile};

/// The folder of Downloads the files go to, one folder for each record.
const FOLDER: &str = "mzLab files";

/// The record listed last, and the sign that stops the download under way.
static RECORD: Mutex<Option<Arc<Record>>> = Mutex::new(None);
static STOP: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `public-files/1` of the record that `link` names; an error is its `{error_key, params}`.
#[tauri::command]
pub(crate) async fn public_list(link: String) -> Result<String, String> {
    let r = blocking(move || list(&Web::default(), &link))
        .await?
        .map_err(|e| e.to_json())?;
    let doc = r.json(&r.runs(), false);
    *locked(&RECORD) = Some(Arc::new(r));
    Ok(doc)
}

/// Downloads the runs `names` of the record listed last and registers their files; the bytes so far go to the page as `public-got`.
#[tauri::command]
pub(crate) async fn public_open(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    names: Vec<String>,
) -> Result<Vec<PickedFile>, String> {
    let st = state.inner().clone();
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = locked(&STOP).replace(stop.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    let record = locked(&RECORD).clone();
    let done = blocking(move || {
        let out = |d: &str| Error::new("err.run.output").with("detail", d);
        let r = record.ok_or_else(|| out("no list was read"))?;
        let dirs = app.path();
        let root: PathBuf = export_saved::folder(dirs.download_dir().ok(), dirs.home_dir().ok())
            .ok_or_else(|| out("no Downloads folder"))?
            .join(FOLDER)
            .join(format!("{} {}", r.link.archive.name(), r.link.id));
        let (mut got, mut told) = (0u64, 0u64);
        let paths = save_in(
            &Web::default(),
            &r,
            &r.pick(&names)?,
            &root,
            &stop,
            &mut |n| {
                got += n;
                if got - told > 2_000_000 {
                    told = got;
                    let _ = app.emit("public-got", got);
                }
            },
        )?;
        let (folders, files): (Vec<_>, Vec<_>) = paths.iter().cloned().partition(|p| p.is_dir());
        crate::recent_cmd::note(&app, &files, Kind::File);
        crate::recent_cmd::note(&app, &folders, Kind::Folder);
        Ok::<_, Error>(register(&st, paths))
    });
    done.await?.map_err(|e| e.to_json())
}

/// Stops the download under way; the files already whole stay.
#[tauri::command]
pub(crate) fn public_stop() {
    if let Some(s) = locked(&STOP).take() {
        s.store(true, Ordering::Relaxed);
    }
}
