//! The commands of the «Convert with ProteoWizard» button (`wiff2-app.js`): the system dialog picks the `.wiff2`, the mzML go to the page
//! through the queue of the files opened from outside.

use mzlab_desktop::dialog;
use mzlab_desktop::opening::Pending;
use mzlab_desktop::wiff2::{self, Why};
use tauri::{AppHandle, Emitter, Manager};

/// `""` when the mzML are queued or the dialog was closed, else `missing`, `cancelled` or the converter's own words.
#[tauri::command]
pub async fn wiff2_convert(app: AppHandle) -> Result<String, String> {
    let dlg = dialog::at_desktop(&app).add_filter("SCIEX wiff2", &["wiff2", "WIFF2"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_files())
        .await
        .map_err(|e| e.to_string())?;
    let paths: Vec<_> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(String::new());
    }
    let out = std::env::temp_dir().join(format!("mzlab-wiff2-{}", std::process::id()));
    super::blocking::blocking(move || match wiff2::convert(&paths, &out, None) {
        Ok(made) => {
            app.state::<Pending>().push(made);
            let _ = app.emit("mzlab-open", ());
            String::new()
        }
        Err(Why::Missing) => "missing".into(),
        Err(Why::Cancelled) => "cancelled".into(),
        Err(Why::Failed(why)) => why,
    })
    .await
}

#[tauri::command]
pub fn wiff2_cancel() {
    wiff2::cancel();
}
