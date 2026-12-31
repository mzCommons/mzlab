//! Interface zoom of the window: the command `ui_zoom` (keys of the page) and the View menu of macOS (`menu.rs`),
//! the level kept in the data folder of the app and applied at the start. WebKit and WebView2 scale text and charts together
//! (devicePixelRatio follows, so the canvases stay sharp). The site never gets this: there the browser zoom does the job.

use super::data_dir;
use mzlab_desktop::zoom_level;
use tauri::{AppHandle, WebviewWindow};

fn file(app: &AppHandle) -> Option<std::path::PathBuf> {
    data_dir(app).ok().map(|d| d.join("zoom.txt"))
}

fn saved(app: &AppHandle) -> f64 {
    file(app)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map_or(1.0, |t| zoom_level::parse(&t))
}

/// Once the window exists: applies the saved level (the macOS menu lives in `menu.rs`).
pub fn start(app: &tauri::App, win: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    let z = saved(app.handle());
    if z != 1.0 {
        let _ = win.set_zoom(z);
    }
    Ok(())
}

/// `"in"`, `"out"` or `"reset"`; returns the new level.
pub fn apply(app: &AppHandle, win: &WebviewWindow, action: &str) -> f64 {
    let z = zoom_level::next(saved(app), action);
    if win.set_zoom(z).is_ok() {
        if let Some(f) = file(app) {
            let _ = std::fs::write(f, z.to_string());
        }
    }
    z
}

#[tauri::command]
pub fn ui_zoom(app: AppHandle, window: WebviewWindow, action: String) -> f64 {
    apply(&app, &window, &action)
}
