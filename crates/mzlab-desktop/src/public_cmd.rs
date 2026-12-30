//! «Open link» of the start page in the app (docs/agenti/public-link.md): the list and the files of a public record come through the engine of `mzlab-cli file fetch`,
//! so MassIVE, which a browser cannot read, works here too. The files are kept in the Downloads folder of the user and opened from there, like files of the dialog.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mzlab_cli::fetch_cmd::net::{list, look, save_in, Web};
use mzlab_core::publink::Record;
use mzlab_core::Error;
use mzlab_desktop::recent::Kind;
use mzlab_desktop::{export_saved, State};
use tauri::{Emitter, Manager};

use crate::blocking::blocking;
use crate::pick::{register, PickedFile};

/// The folder of Downloads the files go to, one folder for each record.
const FOLDER: &str = "mzLab files";

/// The record listed last with the insides of its archives read since, and the sign that stops the download under way.
static RECORD: Mutex<Vec<Arc<Record>>> = Mutex::new(Vec::new());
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
    *locked(&RECORD) = vec![Arc::new(r)];
    Ok(doc)
}

/// `public-files/1` of what is inside the `.zip` that the record listed last calls `name`.
#[tauri::command]
pub(crate) async fn public_look(name: String) -> Result<String, String> {
    let outer = of(None).map_err(|e| e.to_json())?;
    let r = blocking(move || look(&Web::default(), &outer, &name))
        .await?
        .map_err(|e| e.to_json())?;
    let doc = r.json(&r.runs(), false);
    locked(&RECORD).push(Arc::new(r));
    Ok(doc)
}

/// The record listed last, or the inside of its archive `zip`.
fn of(zip: Option<&str>) -> mzlab_core::Result<Arc<Record>> {
    let all = locked(&RECORD);
    let one = all.iter().rfind(|r| r.zip() == zip).cloned();
    one.ok_or_else(|| Error::new("err.run.output").with("detail", "no list was read"))
}

/// Runs of one list: the record's own (`zip` empty) or the ones inside an archive of it.
#[derive(serde::Deserialize)]
pub(crate) struct Asked {
    zip: Option<String>,
    names: Vec<String>,
}

/// Downloads the runs `asked` of the record listed last and registers their files; the bytes so far go to the page as `public-got`.
#[tauri::command]
pub(crate) async fn public_open(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    asked: Vec<Asked>,
) -> Result<Vec<PickedFile>, String> {
    let st = state.inner().clone();
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = locked(&STOP).replace(stop.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    let done = blocking(move || {
        let out = |d: &str| Error::new("err.run.output").with("detail", d);
        let r = of(None)?;
        let dirs = app.path();
        let root: PathBuf = export_saved::folder(dirs.download_dir().ok(), dirs.home_dir().ok())
            .ok_or_else(|| out("no Downloads folder"))?
            .join(FOLDER)
            .join(format!("{} {}", r.link.archive.name(), r.link.id));
        let (mut got, mut told) = (0u64, 0u64);
        let mut on = |n| {
            got += n;
            if got - told > 2_000_000 {
                told = got;
                let _ = app.emit("public-got", got);
            }
        };
        let mut paths = Vec::new();
        for a in &asked {
            let r = of(a.zip.as_deref())?;
            // the files of an archive go into a folder with its name
            let to = root.join(a.zip.as_deref().map_or("", |z| &z[..z.len() - 4]));
            let runs = r.pick(&a.names)?;
            paths.extend(save_in(&Web::default(), &r, &runs, &to, &stop, &mut on)?);
        }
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
